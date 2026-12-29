//! What to do about an error. Each rule recognises a failure by words in its
//! message or details and gives the user concrete steps plus the page where
//! the fix happens. The first matching rule wins, so specific rules come
//! before general ones. Rules are written from real failure logs; add a test
//! with the real message when adding a rule.
//!
//! The interface's other languages: `troubleshooting.zh-CN.json` beside this file holds the
//! Simplified Chinese of every rule's cause, steps and button label and of the app's fixed error
//! titles, keyed by the English text itself. `translations` puts them beside an error; the
//! English fields stay exactly as they are (tests below keep the file complete).
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HelpAction {
    pub label: String,
    /// App page: settings, setup, project, prepare, appearance, physics, build, logs.
    pub page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Help {
    /// A one-line plain explanation of what went wrong.
    pub cause: String,
    pub steps: Vec<String>,
    pub action: Option<HelpAction>,
}

struct Rule {
    /// Any of these (lowercase) words in the message or details.
    any: &'static [&'static str],
    /// And all of these.
    all: &'static [&'static str],
    cause: &'static str,
    steps: &'static [&'static str],
    action: Option<(&'static str, &'static str)>,
}

const MODEL_TOOLSET_STEPS: &[&str] = &[
    "Download Reduced CSDK 13 (Settings → Get programs and download links), extract it to a short folder such as C:\\CSDK13 and choose that folder in Settings → Community SDK. It compiles the hero model too; nothing else is needed.",
    "Click Detect tools, then Save and check tools. If the Model compiler line offers Compile models with Reduced CSDK 13, click it and save.",
    "Build again.",
    "Only if you keep a model toolset downloaded from Steam: choose it under Settings → Advanced → Downloaded model toolset (older setups).",
];

const TAKEN_TARGET_STEPS: &[&str] = &[FIND_CLIP, "Replace it with a compiled clip file instead, or use the other hero's clip in place of a different clip of this hero."];
const KEPT_PIECE_STEPS: &[&str] = &[
    "Try the same step again: the pieces are cut again from the hero's model.",
    "If it happens again, open step 4, Mesh mapping, switch off the Keep switch of the pieces listed under the part, then click Analyze project on Build & install and build again.",
    "If you need the pieces, send the Copy for support text and the saved log (Logs → Save complete log…).",
];
/// Where a row of the extras is found.
const FIND_ROW: &str = "Open Extras and find the row the message names: on Icons and on Effects → Replace a file it is under Changed, on Sounds turn on Replaced only. The roster picture and the ability pictures are on Select screen.";
/// Where a picture is found.
const FIND_PICTURE: &str = "Find the picture the message names. The roster picture and the ability pictures are on Select screen; every other picture is on Extras → Icons or Extras → Items (turn on Changed only).";
/// The same two steps for a picture that is changed on the Select screen page (`of_select_screen_picture`).
const FIND_ON_SELECT_SCREEN: &str = "On the Select screen page, open the picture the message names: the roster picture is under Roster picture, an ability's picture under Ability pictures.";
/// A replacement whose game file a game update changed: a row of the extras, and a picture of the Select screen page.
const KEEP_ROW: &str = "Compare it with the original and click Keep my replacement (one button over the list keeps all of them when several are marked). Or click Remove replacement (Remove silence for a silenced sound) and choose your file again.";
const KEEP_PICTURE: &str = "Compare it with the original and click Keep my replacement (one button over the ability pictures keeps all of them when several are marked). Or click Remove replacement and choose your picture again.";
/// The steps that read differently for a picture of the Select screen page: the general one, and that page's own.
const SELECT_SCREEN_STEPS: &[(&str, &str)] = &[(FIND_ROW, FIND_ON_SELECT_SCREEN), (FIND_PICTURE, FIND_ON_SELECT_SCREEN), (KEEP_ROW, KEEP_PICTURE)];
const FIND_CLIP: &str = "On the Motion page, find the clip the message names. An animation of a menu screen is on the Select screen page under Menu animations; a row the list cannot show is under Other saved rows.";
/// A row without a file or a clip, or of a clip that is not the hero's: no list of either page shows it.
const FIND_OTHER_ROW: &str = "Open the Motion page (in the side bar when the top bar is set to Expert). The row is at the bottom, under Other saved rows.";
const FILE_GONE: &str = "The file you chose for this replacement is not where it was: it was moved, renamed or deleted, or its drive is not connected. The project remembers where the file is; it does not keep a copy.";
const FILE_BACK: &str = "Put the file back where it was, choose it again, or remove the replacement.";
/// The cause for a file of the project that is not a row of the extras.
const PROJECT_FILE_GONE: &str = "The file named in the message is not where it was: it was moved, renamed or deleted, or its drive is not connected. The project remembers where the file is; it does not keep a copy.";
/// The cause for a chosen file that is none, a folder or of another kind.
const NO_MODEL_THERE: &str = "The app reads a model from this file, and that takes a Blender, GLB, glTF, FBX or MMD file. None is chosen, or what is chosen is a folder or a file of another kind.";
/// After a file the check of the model reads was put back or chosen again.
const CHECK_AND_PREPARE: &str = "On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
const MADE_TARGET_STEPS: &[&str] = &[FIND_CLIP, "Replace it with a compiled clip file instead, or make another clip from your animation."];

/// Where a path in the workspace is too long for Blender.
const SHORTER_WORKSPACE: &str = r"Open Settings and choose a shorter Workspace folder, for example C:\DMB.";
const SHORTER_DATA_FILE: &str = "Or, when it names a data file of a glTF file (.bin), export the glTF file again with shorter folder and file names.";

const RULES: &[Rule] = &[
    // A path in the workspace that Blender could not open (deadlock-preparation source.rs `TooLong::refusal`), by what
    // was chosen. First: the names of the files in it can hold any words.
    Rule { any: &["the workspace folder is too long for blender: "], all: &[],
        cause: "The app puts files for Blender into the Workspace folder. The path of that folder is so long that Blender could not open them.",
        steps: &[SHORTER_WORKSPACE, "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    // The game's tools (error.rs `native_path_title`, or its details under another title). Such a file keeps the name it has in the game.
    Rule { any: &["is too long for the game's tools: it has ", "choose a shorter workspace; keep the original asset filename"], all: &[],
        cause: "The app puts the files for the game's tools into the Workspace folder, the game's own files among them. That folder is so deep that the path of the file that the message names gets too long.",
        steps: &[SHORTER_WORKSPACE, "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    // A folder of the tools, not the Workspace folder (error.rs `tools_folder`).
    Rule { any: &["the community sdk folder is too deep for the game's tools: "], all: &[],
        cause: "The app compiles in the Community SDK folder, and a file there gets a path that is too long for the game's tools.",
        steps: &[r"Move the Community SDK folder to a short path such as C:\CSDK13.", "In Settings, choose it there at Community SDK, and its resourcecompiler.exe at Resource compiler.", "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the model compiler toolset folder is too deep for the game's tools: "], all: &[],
        cause: "The app compiles in the Model compiler toolset folder, and a file there gets a path that is too long for the game's tools.",
        steps: &[r"Move the Model compiler toolset folder to a short path such as C:\DMBTools\toolset.", "In Settings → Advanced → Downloaded model toolset (older setups), choose it there at Model compiler toolset, with its Model compiler executable and Model compiler game folder.", "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    // An MMD file whose own path is too long (`LongFile::Source`).
    Rule { any: &["the path of the model file ("], all: &["is too long for blender: it has "],
        cause: "Blender opens an MMD file where it is, and the path of the one that the message names is too long for it.",
        steps: &[r"Move the folder with the file to a shorter path, for example C:\Models.", "Then choose the file there on Character & model.", CHECK_AND_PREPARE],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["the path of the gun file ("], all: &["is too long for blender: it has "],
        cause: "Blender opens an MMD file where it is, and the path of the one that the message names is too long for it.",
        steps: &[r"Move the folder with the file to a shorter path, for example C:\Models.", "Then choose the file there on Prepare model at Gun from another file (optional): on the Gun tab, or under Model file & orientation while the model is not checked.", CHECK_AND_PREPARE],
        action: Some(("Open Prepare model", "prepare:weapon")) },
    Rule { any: &["the path of the garment file ("], all: &["is too long for blender: it has "],
        cause: "Blender opens an MMD file where it is, and the path of the one that the message names is too long for it.",
        steps: &[r"Move the folder with the file to a shorter path, for example C:\Models.", "Then choose the file there under Physics & preview → Tested cloth setup → Additional garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["the path of the file of attached prop "], all: &["is too long for blender: it has "],
        cause: "Blender opens an MMD file where it is, and the path of the one that the message names is too long for it.",
        steps: &[r"Move the folder with the file to a shorter path, for example C:\Models.", "Then choose the file there under Appearance & weapons → Accessories & props → Attached props.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    Rule { any: &["the path of the gun file (", "the path of a file of the gun ("], all: &["is too long for blender: it would have "],
        cause: "The app copies the gun file and the files it uses into the workspace, where Blender opens them. The path of the one that the message names would be too long for Blender there.",
        steps: &[SHORTER_WORKSPACE, "Or, when the message names the gun file, give that file a shorter name. Then choose it again on Prepare model at Gun from another file (optional): on the Gun tab, or under Model file & orientation while the model is not checked.", SHORTER_DATA_FILE, CHECK_AND_PREPARE],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the path of the garment file (", "the path of a file of the added garment ("], all: &["is too long for blender: it would have "],
        cause: "The app copies the file of the added garment and the files it uses into the workspace, where Blender opens them. The path of the one that the message names would be too long for Blender there.",
        steps: &[SHORTER_WORKSPACE, "Or, when the message names the garment file, give that file a shorter name. Then choose it again under Physics & preview → Tested cloth setup → Additional garment.", SHORTER_DATA_FILE, CHECK_AND_PREPARE],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the path of the file of attached prop ", "the path of a file of attached prop "], all: &["is too long for blender: it would have "],
        cause: "The app copies the attached prop's file and the files it uses into the workspace, where Blender opens them. The path of the one that the message names would be too long for Blender there.",
        steps: &[SHORTER_WORKSPACE, "Or, when the message names the prop's file, give that file a shorter name. Then choose it again under Appearance & weapons → Accessories & props → Attached props.", SHORTER_DATA_FILE, CHECK_AND_PREPARE],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the path of the object's file (", "the path of a file of the object ("], all: &["is too long for blender: it would have "],
        cause: "The app copies the object's file and the files it uses into the workspace, where Blender opens them. The path of the one that the message names would be too long for Blender there.",
        steps: &[SHORTER_WORKSPACE, "Or, when the message names the object's file, give that file a shorter name. Then choose it again in Extras → Objects.", SHORTER_DATA_FILE, "Prepare the object's file again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the path of the model file (", "the path of a file of the model ("], all: &["is too long for blender: it would have "],
        cause: "The app copies your model file and the files it uses into the workspace, where Blender opens them. The path of the one that the message names would be too long for Blender there.",
        steps: &[SHORTER_WORKSPACE, "Or, when the message names your model file, give that file a shorter name. Then choose it again on Character & model.", SHORTER_DATA_FILE, CHECK_AND_PREPARE],
        action: Some(("Open Settings", "settings")) },
    // A game file that could not be read (`unread::UNREAD`): before the rules for the reason in its
    // details, which may not be true then. Any page can say it, so no button names one page.
    Rule { any: &["some of the game's files could not be read, for example because the game is being updated"], all: &[],
        cause: "One of the game's files is missing, or another program has it open. Both happen while Steam updates the game.",
        steps: &["Wait until Steam has finished updating the game.", "Then do the same again. For a list in Extras, click Reload assets.", "If it still happens, let Steam verify the game files."],
        action: None },
    // The build analyzes the project again first (build.rs) and refuses what still
    // needs a choice; Build & install may start a build without a current analysis.
    // Keep these phrases in step with `BUILD_REFUSALS` in src/build/readiness.ts.
    Rule { any: &["review mesh mappings, materials, lods and unskinned meshes before building", "model compilation stopped by vertex preflight"], all: &[],
        cause: "The build checked the project again before starting, and something still needs a choice: a mesh mapping, a material, the detail levels, meshes without skin weights, or a mesh over the vertex limit.",
        steps: &["Open Build & install and click Analyze project: the list there shows what is left, each item with a button that opens the place to fix it.", "Fix the items on the list, then build again."],
        action: Some(("Open Build & install", "build")) },
    // Test my setup → Paths in Settings (setup_test.rs path_step). Its details list every
    // wrong path, the model compiler's among them, so this rule comes before the tools' own.
    Rule { any: &["settings has a wrong path"], all: &[],
        cause: "One or more paths in Settings point at the wrong file or folder, or are empty; the details list each one and what is wrong with it.",
        steps: &["Open Settings → Folders and tools: the wrong paths are marked in red.", "Click Detect tools, or the Fix button beside the marked paths, or choose each marked path yourself.", "Click Check paths (in the new-user setup: Save and check tools), then run Test my setup again."],
        action: Some(("Open Settings", "settings")) },
    // The app's own checks of its own work (`CoreError::inner`): one honest message.
    Rule { any: &["the app found a fault in its own work"], all: &[],
        cause: "A check the app makes on its own work failed on this step. Nothing you chose caused it.",
        steps: &["Try the same step again: for a build, click Build mod on Build & install again.", "If it comes back, send the Copy for support text and the saved log (Logs → Save complete log…)."],
        action: Some(("Open Logs", "logs")) },
    // Opening a project or a model file (app.rs): one message for each kind of file the
    // app could not read, the reader's own words in the details.
    Rule { any: &["the project file is not there any more"], all: &[],
        cause: "The project file was moved, renamed or deleted since it was last opened (the details name the path).",
        steps: &["Click Open… in the top bar and choose the project file where it is now (its name usually ends in .dmb.json)."],
        action: None },
    Rule { any: &["the project file could not be read"], all: &[],
        cause: "Windows did not let the app read the project file (its own words are in the details): another program holds it, or the folder may not be read.",
        steps: &["Close programs that sync or back up that folder, then click Open… in the top bar again.", "If the file is on a removable or network drive, copy it to a folder on this PC and open the copy."],
        action: None },
    Rule { any: &["this file is not a project of this app, or it is damaged"], all: &[],
        cause: "The file holds no project the app can read: it is another JSON file (an outfit preset or a step timing report, for example), or it was cut short or edited by hand.",
        steps: &["Click Open… in the top bar and choose the project file you saved with Save (its name usually ends in .dmb.json).", "If that file is damaged, open an earlier copy of it, for example from your backup."],
        action: None },
    Rule { any: &["the project file holds a value this version of the app does not accept"], all: &[],
        cause: "The project was saved by a newer version of the app, or a value in it was edited by hand (the details name it).",
        steps: &["Open it with the newer version of the app that saved it, or update the app.", "If you edited the file by hand, undo that edit and open it again."],
        action: None },
    Rule { any: &["the model file could not be read"], all: &[],
        cause: "The model file is not there any more, or Windows did not let the app read it (its own words are in the details).",
        steps: &["On Character & model, click Choose model file… (or Choose another model…) and choose the file where it is now.", "If another program holds it, close that program first; a file on a removable or network drive is best copied to this PC."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["the model file is larger than 512 mib, the most the app reads"], all: &[],
        cause: "The app reads model files up to 512 MiB, and this one is larger.",
        steps: &["In Blender, remove what the hero does not need (hidden meshes, extra detail levels, unused shape keys) and export the model again.", "Or choose the Blender, FBX, glTF or MMD file itself with Choose model file… (or Choose another model…) on Character & model: the app prepares it on Prepare model."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["the model file changed while the app read it"], all: &[],
        cause: "Another program was still writing the model file while the app read it.",
        steps: &["Wait until the program that writes the file is done (an export or a copy), then choose it again with Choose model file… (or Choose another model…) on Character & model."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["this dmx file could not be read: it is damaged, or it is not a dmx model"], all: &[],
        cause: "The app reads the binary and text DMX models that Source 2 tools write. This file is damaged (a copy or export that did not finish) or is another kind of file named .dmx; the details give the reader's words.",
        steps: &["Export the DMX again and choose it with Choose model file… (or Choose another model…) on Character & model.", "Or choose the Blender, FBX, glTF or MMD file itself: the app prepares it on Prepare model and writes the DMX for you."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["this glb or gltf file could not be read for the preview"], all: &[],
        cause: "The preview reads GLB and glTF files itself, and this one is damaged (a download or export that did not finish), is missing the .bin or picture files a .gltf names, or is another kind of file.",
        steps: &["Export the model again as one .glb file (it carries its data and pictures inside), then choose it again on Prepare model.", "For a .gltf, keep its .bin and picture files beside it in the same folder."],
        action: Some(("Open Prepare model", "prepare")) },
    // Building, packing and installing the mod (deadlock-pipeline build.rs, package.rs)
    // and finding a free VPK slot (vpk_slots.rs). Every message whose one fix is a new
    // build ends with `build::BUILD_AGAIN`.
    Rule { any: &["build the mod again on build & install, then install it"], all: &[],
        cause: "The mod file no longer matches the project or the game as they are now (the message says what changed), so the app does not install it.",
        steps: &["Click Build mod on Build & install: the mod is built from the project and the game as they are now.", "With Install after successful validation and packaging switched on (Customize build → Output settings), the new build is installed right after it."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["compile replacement model is off"], all: &[],
        cause: "The mod would be packed with a compiled model left from an earlier build, which may not match the project.",
        steps: &["On Build & install, open Customize build → Output settings and switch on Compile replacement model.", "Click Build mod."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["and the build was not allowed to replace it"], all: &[],
        cause: "The project's output folder already holds a mod file of this VPK slot, and this build was started without leave to replace it.",
        steps: &["Click Build mod on Build & install: it replaces the project's own output."],
        action: Some(("Open Build & install", "build")) },
    // A mod over one mod file's 2 GiB (deadlock-pipeline mod_fit.rs, before compiling and
    // before packing; the VPK writer's own refusal is the last guard).
    Rule { any: &["would not fit in one mod file", "single-file vpk exceeds the supported 2 gib limit"], all: &[],
        cause: "One mod file holds at most 2 GiB, and this mod is larger. Large pictures take most of it: each different picture of 8192 × 8192 takes about 86 MB in the mod, one of 4096 × 4096 about 22 MB. Materials that use the same picture share it.",
        steps: &["The message names the largest pictures and the materials that use them.", "Save a smaller copy of each of those pictures in an image editor (half the width and height takes a quarter of the space), then open Appearance & weapons → Materials and choose the copy for those materials.", "Build again."],
        action: Some(("Open Appearance & weapons", "appearance")) },
    Rule { any: &["changed while the model compiled"], all: &[],
        cause: "A file the build had made changed before the compiler finished, so the result could not be trusted.",
        steps: &["Close programs that sync or back up the workspace folder, or choose a Workspace folder outside them in Settings.", "Click Build mod again and wait until it ends."],
        action: Some(("Open Build & install", "build")) },
    // deadlock-materials source_surfaces.rs: surfaces from the model's file (two_sided, color_alpha).
    Rule { any: &["material source missing for its surface from the model's file"], all: &[],
        cause: "The build writes each material's file, then adds what the model's own file says about its surfaces (drawn from both sides, or see-through where its colour picture is clear). The material file the message names was gone by then: another program removed or moved files in the build's folder while the mod was being built.",
        steps: &["Close programs that sync or back up the workspace folder, or choose a Workspace folder outside them in Settings.", "Click Build mod again and wait until it ends."],
        action: Some(("Open Build & install", "build")) },
    // texture_size.rs: a material's picture that cannot be decoded. The message names the build's own copy of it.
    Rule { any: &["cannot prepare texture"], all: &["error decoding"],
        cause: "A picture chosen for a material cannot be read as a picture: the file is damaged, or it is not a picture although its name ends like one. The message names the build's own copy of the picture, not your file.",
        steps: &["Open Appearance & weapons → Materials and find the material whose picture file is damaged or not a picture.", "Choose another picture for that material.", "Build again."],
        action: Some(("Open Appearance & weapons", "appearance")) },
    Rule { any: &["a colour picture cannot be read for its transparency"], all: &[],
        cause: "The model's own file draws this material see-through where its colour picture is clear, so the build reads that picture's transparency, and the picture could not be read: the file is damaged, is of a kind the build does not read (it reads PNG, JPEG, TGA, TIFF and EXR), or holds another kind of picture than its name says. The message names the material and the picture, then the reader's words.",
        steps: &["Open the picture in an image editor and save a copy of it as PNG, then open Appearance & weapons → Materials and choose the copy as the Base color of the material the message names.", "Build again."],
        action: Some(("Open Appearance & weapons", "appearance")) },
    Rule { any: &["a transparency mask cannot be written"], all: &[],
        cause: "From a colour picture's transparency the build writes a grey picture beside it, and it could not: a file of that name was already in the build's folder (the message names it), or the grey picture could not be made.",
        steps: &["Click Build mod again and wait until it ends.", "If it keeps happening, open Logs, copy the lines around the failure and send them with the technical details below."],
        action: Some(("Open Build & install", "build")) },
    // deadlock-materials face_layers.rs: face layers (blush, tears) hidden or shown at build. Before
    // the rule of a replacement picture in Extras, which "the image format could not be determined" would match.
    Rule { any: &["material source missing for a face layer"], all: &[],
        cause: "The build writes each material's file, then hides each face layer (blush, tears) or shows it as chosen in Appearance & weapons → Face → Face details. The material file of the face layer the message names was gone by then: another program removed or moved files in the build's folder while the mod was being built.",
        steps: &["Close programs that sync or back up the workspace folder, or choose a Workspace folder outside them in Settings.", "Click Build mod again and wait until it ends."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["face layer image cannot be read"], all: &[],
        cause: "A face layer you show (Appearance & weapons → Face → Face details) is drawn with soft edges from its colour picture's transparency, so the build reads that picture, and it could not be read: the file is damaged, or it is not a picture the build can read. The message names the picture, then the reader's words.",
        steps: &["Open the face layer's colour picture in an image editor and save a copy of it as PNG, then open Appearance & weapons → Materials and choose the copy as the Base color of the face layer's material.", "Or hide that face layer in Appearance & weapons → Face → Face details.", "Build again."],
        action: Some(("Open Appearance & weapons", "appearance")) },
    Rule { any: &["face layer mask cannot be written"], all: &[],
        cause: "For a face layer you show, the build makes a grey picture from its colour picture's transparency, and it could not make it.",
        steps: &["Click Build mod again and wait until it ends.", "If it keeps happening, open Logs, copy the lines around the failure and send them with the technical details below."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a replacement on the motion page that is switched on"], all: &[],
        cause: "A clip on the Motion page is switched on but has no game clip chosen for it to replace, so the build does not know where it goes.",
        steps: &["On the Motion page, find the clip the message names and choose the game clip it replaces, or switch it off.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["has no game file chosen to replace", "two extras that are switched on replace the same game file", "a hero color that is switched on has no material chosen", "and no extra is switched on, so there is nothing to build"], all: &[],
        cause: "A choice on Extras keeps the mod from being built; the message names it.",
        steps: &["Open Extras and fix what the message names: choose the missing game file or material, switch one of two extras off, or switch an extra on.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["set packaging backend back to builtin"], all: &[],
        cause: "The app packs the mod with its own packer (Packaging backend builtin) unless Settings says to use Valve's vpk.exe, and that choice could not be used.",
        steps: &["Switch the top bar to Expert and open Settings → Advanced: Packaging backend shows only in Expert.", "Set Packaging backend to builtin (nothing else is needed), or choose a working vpk.exe as External VPK tool.", "Click Save settings, then build again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["choose the deadlock folder in settings", "choose the deadlock folder itself"], all: &[],
        cause: "The app installs the mod into the game's addons folder and looks there for free VPK slots, so it needs the Deadlock folder.",
        steps: &["Open Settings → Folders and tools and set Deadlock installation to the Deadlock folder itself (…\\steamapps\\common\\Deadlock), or click Detect tools.", "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["does not match the built mod"], all: &[],
        cause: "The app read back the copy it wrote and it differs from the mod it built, so the copy was not kept.",
        steps: &["Close Deadlock and any mod manager, sync or backup program that watches the folder, then try again.", "If it happens again, check that the disk has free space and no errors."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["choose a vpk slot from 02 to 99"], all: &[],
        cause: "The game loads its own archive as pak01_dir.vpk, so a mod uses the numbers 02 to 99.",
        steps: &["On Build & install, set VPK slot to a number from 02 to 99, or click Choose free slot.", "Try again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["and replacing it is not allowed"], all: &[],
        cause: "A mod file of this VPK slot is already in the folder, and the build or installation was not allowed to replace it.",
        steps: &["On Build & install, click Choose free slot to use a number no other mod has.", "Or, to replace that file, open Customize build → Output settings → Replace existing output and switch on Replace an existing installed VPK at the selected slot.", "Close Deadlock first if it is running, then try again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["every vpk slot from pak02 to pak99 is taken"], all: &[],
        cause: "The game loads only pak02 to pak99 from its addons folder, and each number is used by a mod there or by an earlier build of this project.",
        steps: &["Remove a mod you no longer use from the game's addons folder (game\\citadel\\addons in the Deadlock folder), then click Choose free slot again.", "Or type a VPK slot on Build & install and switch on Replace an existing installed VPK at the selected slot to replace the mod there."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["characters that are not valid unicode"], all: &[],
        cause: "A folder path holds characters the app cannot read back exactly, so it cannot look in it.",
        steps: &["Open Settings → Folders and tools and choose a Deadlock installation and a Workspace folder whose paths use plain letters and digits.", "Click Save settings, then click Choose free slot again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["to find a free vpk slot"], all: &["could not read"],
        cause: "The app could not read the folder named in the message, where it looks for mod files.",
        steps: &["Check that the folder exists and that Windows lets you open it; close a program that may hold it (a mod manager, an antivirus scan).", "Click Choose free slot again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a choice of the project is not valid"], all: &[],
        cause: "One of the project's choices is not valid; the technical details name it.",
        steps: &["Open Technical details below to see which choice.", "Change it on its page, or open the project file again; then try again."],
        action: None },
    // The model compiler's own settings (deadlock-model modeldoc.rs, deadlock-tools
    // toolchain.rs) and the animation graph adapter (deadlock-pipeline compilation.rs).
    Rule { any: &["the model compiler could not load these modeldoc classes", "could not tell which modeldoc format the model compiler reads", "format, which the app cannot write. choose reduced csdk 13"], all: &[],
        cause: "The model compiler chosen in Settings cannot compile the hero model the way the app writes it: its files do not belong together, or it reads another ModelDoc format.",
        steps: MODEL_TOOLSET_STEPS,
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["set model compiler backend back to auto"], all: &[],
        cause: "Settings names a model compiler backend the app does not know.",
        steps: &["Switch the top bar to Expert and open Settings → Advanced: Model compiler backend shows only in Expert.", "Set Model compiler backend to auto, click Save settings, then build again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["animation graph adapter"], all: &[],
        cause: "With Animation graph mode Configured adapter, the build compiles the animation graph with the program chosen as Animation graph adapter, and that program could not be used.",
        steps: &["Open Motion and choose another Animation graph mode, such as Automatic, unless you need your own adapter.", "Or choose a working program as Animation graph adapter in Settings → Advanced and click Save settings.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    // The model's own arms (deadlock-preparation own_arms.rs; the first three
    // are also raised by worker.py inside a Blender run, so before the Blender rules).
    Rule { any: &["the model's own arms are made with preserve source proportions only"], all: &[],
        cause: "The model's own arms are kept only when the model keeps its own proportions.",
        steps: &["Open Prepare model → Fit & review → Proportions and choose Model fitting → Preserve source proportions to keep the model's own arms, or choose Arms → Arms fitted to the hero.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["own arms need a model with its own skeleton"], all: &[],
        cause: "The model's own arms are made from the model's own arm bones, and this model has no skeleton.",
        steps: &["Choose a model file that includes its skeleton (armature) on Prepare model, or open Fit & review → Proportions and choose Model fitting → Arms → Arms fitted to the hero.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["own arms are not available on a hero with a long or uneven arm"], all: &[],
        cause: "This hero has an unusually long or uneven arm, and the model's own arms are not made for such a hero yet.",
        steps: &["Open Prepare model → Fit & review → Proportions and choose Model fitting → Arms → Arms fitted to the hero, or choose another hero.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["a corrected scene cannot be re-exported while the model keeps its own arms"], all: &[],
        cause: "A corrected Blender scene cannot be exported again while the model keeps its own arms.",
        steps: &["Make the correction in the model's own source file instead.", "Open Prepare model, choose that file and click Prepare model."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["own arms need the hero's animations"], all: &[],
        cause: "The model's own arms are fitted to the hero's own animations, and the game's animations could not be read.",
        steps: &["Open Settings and click Check paths: the Deadlock folder and game archive must be green.", "Open Prepare model and click Prepare model again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["own arms need the fit of the model's skeleton"], all: &[],
        cause: "The preparation did not save the fit of the model's skeleton, which the model's own arms are made from.",
        steps: &["Open Prepare model and click Prepare model again.", "If it happens again, open Logs and send the lines around the failure."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["own arms cannot reach the hero's hands"], all: &[],
        cause: "The model's own arms are too short or too long to reach this hero's hands in its animations, so the hands would stay away from the gun.",
        steps: &["Open Prepare model → Fit & review → Proportions and choose Model fitting → Arms → Arms fitted to the hero.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["own arms add arm bones that a tested cloth setup was not made with"], all: &[],
        cause: "A tested cloth setup is compiled for one replacement model, and the model's own arms add bones that setup was not made with.",
        steps: &["Open Physics & preview → Physics mode and choose Automatic secondary motion or Preserve original physics, or open Prepare model → Fit & review → Proportions, choose Model fitting → Arms → Arms fitted to the hero and prepare the model again.", "Click Analyze project again."],
        action: Some(("Open Physics & preview", "physics")) },
    // Separate parts of the user's own model switched off with a tested cloth setup
    // (deadlock-pipeline own_parts.rs TESTED_CLOTH, at Analyze).
    Rule { any: &["separate parts of your model are switched off, and a tested cloth setup"], all: &[],
        cause: "Some separate parts of your model are switched off on Mesh mapping, and a tested cloth setup is compiled for your whole model, so the two cannot be used together.",
        steps: &["Open Mesh mapping and switch your model's separate parts back on (the list under the part that shows your mesh), or open Physics & preview → Physics mode and choose Automatic secondary motion or Preserve original physics.", "Click Analyze project again."],
        action: Some(("Open Mesh mapping", "mapping")) },
    // Separate parts of the user's own model switched after Analyze
    // (deadlock-pipeline own_parts.rs CHANGED_AFTER_ANALYSIS, at the build's preparation).
    Rule { any: &["your model's separate parts changed after analysis"], all: &[],
        cause: "Your model's separate parts were switched on or off on Mesh mapping after the project was analyzed, so the analysis no longer describes the model the build would make.",
        steps: &["Click Analyze project again.", "Build again."],
        action: Some(("Open Mesh mapping", "mapping")) },
    // Feet on the floor with Leg joints on the hero's joints (deadlock-preparation
    // fitting.rs and own_arms.rs add_own_ankles; the first two are also raised by
    // worker.py inside a Blender run, in its own words).
    Rule { any: &["cannot be used with a leg joints choice that puts the legs on the hero's joints"], all: &[],
        cause: "Shortening or lengthening the legs, or moving the whole character up or down, would take the legs off the hero's joints that the Leg joints choice put them on.",
        steps: &["Open Prepare model → Fit & review → Feet and choose Feet on the floor → Line up the ankles or Shorten the shins, or open Fit & review → Legs and choose another Leg joints choice.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["shorten the shins works only with preserve source proportions"], all: &[],
        cause: "Shorten the shins keeps the hips and knees on the hero's joints, so it needs Preserve source proportions with a Leg joints choice that puts the legs there.",
        steps: &["Open Prepare model → Fit & review → Legs and choose Leg joints → Hip joints, and legs on the hero's joints (with Model fitting → Preserve source proportions), or open Fit & review → Feet and choose another Feet on the floor choice.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["shorten the shins needs a model with its own skeleton"], all: &[],
        cause: "With Shorten the shins the feet turn about the model's own ankles, and this model has no skeleton to take them from.",
        steps: &["Open Prepare model → Fit & review → Feet and choose another Feet on the floor choice, or choose a model file that includes its skeleton (armature).", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["a corrected scene cannot be re-exported with feet on the floor"], all: &[],
        cause: "A corrected Blender scene cannot be exported again while the shins are shortened and the feet turn about the model's own ankles.",
        steps: &["Make the correction in the model's own source file instead.", "Open Prepare model, choose that file and click Prepare model."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["shorten the shins needs the fit of the model's skeleton"], all: &[],
        cause: "The preparation did not save the fit of the model's skeleton, which the model's own ankles are made from.",
        steps: &["Open Prepare model and click Prepare model again.", "If it happens again, open Logs and send the lines around the failure."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["shorten the shins adds ankle bones that a tested cloth setup was not made with"], all: &[],
        cause: "A tested cloth setup is compiled for one replacement model, and the model's own ankles add bones that setup was not made with.",
        steps: &["Open Physics & preview → Physics mode and choose Automatic secondary motion or Preserve original physics, or open Prepare model → Fit & review → Feet, choose another Feet on the floor choice and prepare the model again.", "Click Analyze project again."],
        action: Some(("Open Physics & preview", "physics")) },
    Rule { any: &["the own arms or own ankles of this prepared model are missing or changed"], all: &[],
        cause: "The record of the model's own arms or ankles beside the prepared model is missing or was changed after the model was prepared, so the build cannot trust it.",
        steps: &["Open Prepare model and click Prepare model again.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    // A file the project names outside the extras that is gone. Before the general missing-file rule, which speaks of
    // Settings and the model file. The check of a model (deadlock-preparation source.rs): the gun file, the garment, a prop.
    Rule { any: &["os error 2)", "os error 3)"], all: &["the model file cannot be opened"],
        cause: PROJECT_FILE_GONE,
        steps: &["On Character & model, find Your model.", "Put the file back where it was, or click Choose another model… and choose it again.", CHECK_AND_PREPARE],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["the gun file cannot be opened"],
        cause: PROJECT_FILE_GONE,
        steps: &["On Prepare model, find Gun from another file (optional): on the Gun tab, or under Model file & orientation while the model is not checked.", "Put the file back where it was, choose it again, or clear the field.", CHECK_AND_PREPARE],
        action: Some(("Open Prepare model", "prepare:weapon")) },
    Rule { any: &["the gun file is not where it was when the model was checked"], all: &[],
        cause: PROJECT_FILE_GONE,
        steps: &["On Prepare model, find Gun from another file (optional): on the Gun tab, or under Model file & orientation while the model is not checked.", "Put the file back where it was, choose it again, or clear the field.", CHECK_AND_PREPARE],
        action: Some(("Open Prepare model", "prepare:weapon")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["the garment file cannot be opened"],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Physics & preview → Tested cloth setup and open Additional garment.", "Put the file back where it was, choose it again, or turn off Include an added garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["(a file of the added garment)"], all: &["a file the model was prepared from is not where it was"],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Physics & preview → Tested cloth setup and open Additional garment.", "Put the file back where it was, choose it again, or turn off Include an added garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["the file of attached prop"],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Appearance & weapons → Accessories & props and find the prop with that number under Attached props.", "Put the file back where it was, choose it again, or remove the prop.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    Rule { any: &["(a file of attached prop "], all: &["a file the model was prepared from is not where it was"],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Appearance & weapons → Accessories & props and find the prop with that number under Attached props.", "Put the file back where it was, choose it again, or remove the prop.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    // A file of these that is not chosen, or no model at all (deadlock-preparation source.rs `Chosen`).
    Rule { any: &["no model file is chosen", "the model file is a folder, not a file", "the model file is of a kind that cannot be used"], all: &[],
        cause: NO_MODEL_THERE,
        steps: &["On Character & model, find Your model.", "Click Choose model file… (or Choose another model…) and choose a Blender, GLB, glTF, FBX or MMD file.", CHECK_AND_PREPARE],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["no gun file is chosen", "the gun file is a folder, not a file", "the gun file is of a kind that cannot be used"], all: &[],
        cause: NO_MODEL_THERE,
        steps: &["On Prepare model, find Gun from another file (optional): on the Gun tab, or under Model file & orientation while the model is not checked.", "Choose a Blender, GLB, glTF, FBX or MMD file, or clear the field.", CHECK_AND_PREPARE],
        action: Some(("Open Prepare model", "prepare:weapon")) },
    Rule { any: &["no file is chosen for the added garment", "the garment file is a folder, not a file", "the garment file is of a kind that cannot be used"], all: &[],
        cause: NO_MODEL_THERE,
        steps: &["Open Physics & preview → Tested cloth setup and open Additional garment.", "Choose a Blender, GLB, glTF or FBX file, or turn off Include an added garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["no file is chosen for attached prop ", " is a folder, not a file", " is of a kind that cannot be used"], all: &["attached prop "],
        cause: NO_MODEL_THERE,
        steps: &["Open Appearance & weapons → Accessories & props and find the prop with that number under Attached props.", "Choose a Blender, GLB, glTF or FBX file, or remove the prop.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    // What the check of a model says itself about the garment, the gun file and the props (deadlock-preparation service.rs).
    Rule { any: &["new simulated cloth requires separately validated source 2 simulation data"], all: &[],
        cause: "The added garment is set to Independent cloth simulation. The app cannot make such cloth when it prepares a model.",
        steps: &["Open Physics & preview → Tested cloth setup and open Additional garment.", "Set Garment movement to Follow the character’s bones, or turn off Include an added garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["the garment file is the same as the model file"], all: &[],
        cause: "The same file is chosen as your model and as the added garment, so the garment would be added a second time.",
        steps: &["Open Physics & preview → Tested cloth setup and open Additional garment.", "Turn off Include an added garment, or choose the file that holds only the garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["the gun file is the character source itself"], all: &[],
        cause: "The same file is chosen as your model and as the gun file, so the gun is already in your model.",
        steps: &["On Prepare model, find Gun from another file (optional): on the Gun tab, or under Model file & orientation while the model is not checked.", "Clear the field. To take the gun from another file instead, choose a file that holds only the gun.", "Click Load and check only (under Model file & orientation), choose the gun of your model on the Gun tab, then click Prepare model."],
        action: Some(("Open Prepare model", "prepare:weapon")) },
    Rule { any: &["choose an existing target bone for attached prop "], all: &[],
        cause: "An attached prop follows one bone of the hero. No bone is chosen for this one, or this hero does not have the chosen bone.",
        steps: &["Open Appearance & weapons → Accessories & props and find the prop with that number under Attached props.", "Choose a bone in the prop's list of bones, or remove the prop.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    Rule { any: &[" is the whole character. choose a separate rigid prop file"], all: &[],
        cause: "The same file is chosen as your model and as this attached prop.",
        steps: &["Open Appearance & weapons → Accessories & props and find the prop with that number under Attached props.", "Choose the file that holds only the prop, or remove the prop.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    Rule { any: &["must be rigid geometry without its own skeleton or shape keys"], all: &[],
        cause: "An attached prop follows one bone of the hero as one solid piece. The file of this prop has an armature or shape keys, which such a prop cannot use.",
        steps: &["Open Appearance & weapons → Accessories & props and find the prop with that number under Attached props.", "In Blender, apply the prop's armature and shape keys so that it keeps its look, delete the armature, and save or export the file under the same name. Or choose another file, or remove the prop.", CHECK_AND_PREPARE],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    // A prop's mesh that no part of the hero shows, at the build (deadlock-pipeline inspect.rs PROP_NOT_MAPPED).
    Rule { any: &["map prepared attached prop mesh before building"], all: &[],
        cause: "Prepare model adds an attached prop to your model as a mesh of its own, whose name starts with prop_ and a number. No part of the hero shows that mesh yet, so the prop would be missing in game.",
        steps: &["Open Mesh mapping. If it lists no parts, click Analyze there first.", "Under Not shown in game, click the button that adds the mesh, or open the card of the part that shows your body and tick the mesh the message names.", "Click Analyze and continue, then build again."],
        action: Some(("Open Mesh mapping", "mapping")) },
    // At Analyze and at build (deadlock-pipeline motion.rs, bundle.rs, inspect.rs).
    Rule { any: &["os error 2)", "os error 3)"], all: &["the tested cloth model cannot be opened"],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Physics & preview → Tested cloth setup and find Tested compiled model.", "Put the file back where it was, choose it again, or turn off Use tested hair and cloth physics.", "Analyze and build again."],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["could not load alternate-form project"],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Appearance & weapons → Accessories & props and find the form under Alternate forms. A gun that is its own model is on the page's Gun tab, under Heroes whose gun is its own model.", "Put the file back where it was, choose it again, or remove the form.", "Analyze and build again."],
        action: Some(("Open Appearance & weapons", "appearance:accessories")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["the texture chosen for "],
        cause: PROJECT_FILE_GONE,
        steps: &["Open Appearance & weapons → Materials and find the material the message names.", "Put the file back where it was, or choose it again. If it came with your model, open Prepare model and click Prepare model again.", "Analyze and build again."],
        action: Some(("Open Appearance & weapons", "appearance:materials")) },
    // The gun file is not the one the model was checked with (deadlock-preparation
    // provenance.rs check_weapon_file_selection).
    Rule { any: &["the gun file changed since the model was checked"], all: &[],
        cause: "The gun file of this project was changed after the app last checked the model, so what the app knows about the gun no longer fits the file.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only.", "Look at the Gun tab, then click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    // Attached props and the expression (deadlock-preparation provenance.rs): props changed
    // since the check (at conversion), props or expression changed since the preparation
    // (before Analyze and Build).
    Rule { any: &["the attached props changed since the model was checked"], all: &[],
        cause: "The attached props of this project were changed after the app last checked the model, and the props are part of the checked model.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only.", "Click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["the attached props or the expression changed since the model was prepared"], all: &[],
        cause: "The attached props or the expression were changed after the model was prepared, so the prepared model in use does not have them yet.",
        steps: &["Open Prepare model. If you changed the attached props, open Model file & orientation and click Load and check only first.", "Click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    // What the check of the model knows no longer fits its files or the hero
    // (deadlock-preparation provenance.rs, service.rs): check again, then prepare.
    Rule { any: &["the model file changed since the model was checked", "the attached props were checked by an older version of the app", "a file the model was prepared from is no longer chosen", "a file the model was prepared from changed since the model was checked", "the hero changed since this model was checked and prepared"], all: &[],
        cause: "What the app learned when it checked the model no longer fits the model's files or the project's hero (the message says which), so the model must be checked again before it is prepared.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only (if a file named in the message was moved or renamed by mistake, put it back instead).", "Click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["this model was prepared by an older version of the app", "the prepared model file changed after it was prepared"], all: &[],
        cause: "The prepared model in use was not made by this version of the app as it is now (an older preparation, or a file changed after it was written), so the build does not trust it.",
        steps: &["Open Prepare model and click Prepare model again.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    // The prepared model or its record cannot be read (service.rs check_handoff).
    Rule { any: &["the prepared model file is missing or cannot be read"], all: &[],
        cause: "The prepared model file is not where the project expects it, so there is nothing to build from.",
        steps: &["Open Prepare model and click Prepare model again.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["the record of this model's preparation is missing", "the record of this model's preparation is damaged"], all: &[],
        cause: "Beside the prepared model the app keeps a record of the choices it was made with, and it cannot read that record any more, so it cannot tell whether the model still fits the project.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only.", "Click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["the check of this model's file is missing"], all: &[],
        cause: "Beside the prepared model the app keeps what it read from your model file when it checked it, and it cannot read that any more, so it cannot tell whether the model still fits the project.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only.", "Click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["prepare this humanoid and accept its review"], all: &[],
        cause: "This project's model has no finished preparation, and the build needs one.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only.", "Click Prepare model.", "If your model is a ready-made DMX, attached props and an expression cannot be added to it: switch them off, or choose the Blender, GLB, glTF or FBX file it was made from.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["clothing selection changed. import and prepare the garment again"], all: &[],
        cause: "The added garment of this project was changed, switched on or switched off after the model was prepared, so the prepared model does not have it as chosen now.",
        steps: &["Open Prepare model, open Model file & orientation and click Load and check only.", "Click Prepare model.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    // A saved Fit & review value no choice on the page has (fitting.rs).
    Rule { any: &["choose a supported arm skinning option", "choose a supported model fitting option", "model fitting: choose a supported", "model fitting: align arms to hero joints must be", "model fitting: bend fingers like the hero must be", "model fitting: put finger joints on the hero's must be", "model fitting: turn the feet toward the hero's must be", "model fitting: the own-arms choice must be", "model fitting: character size must be"], all: &[],
        cause: "A saved choice under Fit & review has a value this version of the app does not offer.",
        steps: &["Open Prepare model → Fit & review and choose the setting the message names again.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // Shape keys: no choice yet (the review in service.rs, worker.py and static_face.py inside a
    // Blender failure), an expression the keys cannot make, names the model does not have.
    // Inside a Blender failure, so before the Blender rules.
    Rule { any: &["this model has shape keys", "choose a supported shape key handling option", "or choose an expression (static). animated morphs are not exported"], all: &[],
        cause: "Your model has shape keys, and the conversion keeps one shape of them: the app needs to know which one.",
        steps: &["Open Prepare model → Shape keys.", "Choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static) and set its sliders.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["so an expression cannot be baked from"], all: &[],
        cause: "An expression is baked from the shape keys of your model's meshes, and a mesh has shape keys it cannot be baked from: keys masked by a vertex group, driven or animated keys, or absolute keys.",
        steps: &["Open Prepare model → Shape keys and choose Keep the saved shape (static) or Use the base shape (static) instead.", "Or bake the shape keys into the mesh in Blender, save the file and check the model again.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // made_lids.py inside a Blender failure: the blink from a shape key (Face in the game, Beta).
    Rule { any: &["the blink cannot be made from the shape key"], all: &[],
        cause: "The blink of Face in the game (Beta) is made from the shape key you chose for it, and that shape key cannot make it: your model does not have it, it does not close the eyes, or its mesh changed.",
        steps: &["Open Prepare model → Fit & review → Face in the game.", "Under Blink, choose your model's blink shape key, or choose None, or switch the blink off.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // made_mouth.py inside a Blender failure: the mouth from a shape key (Face in the game, Beta).
    Rule { any: &["the mouth cannot be made from the shape key"], all: &[],
        cause: "The opening mouth of Face in the game (Beta) is made from the shape key you chose for it, and that shape key cannot make it: your model does not have it, it does not open the mouth, the hero has no jaw bone, or its mesh changed.",
        steps: &["Open Prepare model → Fit & review → Face in the game.", "Under Mouth, choose your model's open-mouth shape key, or choose None.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // service::SHAPE_AMOUNT_CHANGED at Analyze or build: the weights were made for another angle.
    Rule { any: &["was made for another angle than the one chosen now"], all: &[],
        cause: "The blink or the opening mouth of Face in the game (Beta) made from your model's shape key is made for one angle when the model is prepared. Its angle, or the shape key, changed since then, so the game would play it by another angle than it was made for.",
        steps: &["Open Prepare model → Fit & review → Face in the game and check the angles.", "Click Prepare model again.", "Build again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["the expression uses shape keys this model does not have"], all: &[],
        cause: "The expression names shape keys your model does not have, for example after another model file was chosen.",
        steps: &["Open Prepare model → Shape keys and click Remove them above the sliders.", "If your model has no shape keys, turn off Bake a static expression into the model on Appearance & weapons → Face instead.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // weapon_fit.py merge_parts, inside a Blender failure: before the Blender rules.
    Rule { any: &["joining the gun's parts changed their geometry"], all: &[],
        cause: "The app joins each gun's parts into one mesh, and the joined mesh did not have the points and faces the parts had together. The app stopped instead of using a changed gun.",
        steps: &["Open Prepare model → Gun and turn off Join each gun's parts into one mesh.", "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["reference presets are not included in this build"], all: &[],
        cause: "This copy of the app was built without the reference presets.",
        steps: &["Open Physics & preview → Automatic motion and choose Automatic — match movement to each part.", "Click Analyze project again. Automatic authors the movement from your model; the reference presets only ever applied to the accepted Haze conversion."],
        action: Some(("Open Physics & preview", "physics")) },
    // secondary.rs: a reference preset chosen for a project of another hero.
    Rule { any: &["reference presets require the haze conversion"], all: &[],
        cause: "The motion preset chosen on Physics & preview was made for one conversion, of Haze, and cannot be used on this hero.",
        steps: &["Open Physics & preview → Automatic motion and choose Automatic — match movement to each part.", "Click Analyze project again."],
        action: Some(("Open Physics & preview", "physics")) },
    Rule { any: &["another operation is running"], all: &[],
        cause: "Another task was still running when you clicked.",
        steps: &["Wait until the status bar at the bottom says Ready, then click again.", "If a step is shown as running and you do not need it, click Cancel in the status bar.", "If it keeps happening with nothing running, restart the app."],
        action: None },
    // Preparing a model without a skeleton: estimate_landmarks (algorithms.py) could
    // not find the joints from the shape. Inside a Blender failure, so before the
    // Blender rules. A file saved without its armature is a common cause.
    Rule { any: &["too little valid humanoid geometry", "expected an upright conventional t/a-pose humanoid", "cannot isolate one head and two legs",
                  "two separated legs were not identified", "missing arm or leg on", "arms must be separated from the torso", "strong asymmetry or multiple characters"], all: &[],
        cause: "The app could not find your model's joints from its shape. That is how a model without a skeleton (armature) is prepared, and this shape did not fit: it needs one person standing upright in a T or A pose.",
        steps: &["Look at the notes under the top bar of Prepare model. If one says the file has no skeleton, the mesh was saved without its armature: choose a file that includes the skeleton, for example an FBX or the original model this mesh came from, or add the skeleton back in Blender and save the file again.",
                 "If your model really has no skeleton, pose it in Blender as one person standing upright, arms away from the body and legs apart, save the file and prepare again.",
                 "If the model lies down or faces sideways, set its orientation under Model file & orientation on Prepare model and check it again."],
        action: Some(("Open Prepare model", "prepare")) },
    // Saved preparation choices the current body roles, or the detection of this
    // version, no longer allow
    // (deadlock-preparation secondary_bones::stale_groups_message, also raised by
    // secondary_bones.py inside a Blender run, so before the Blender rules; and
    // following::stale_message). The review normally shows them on the page first.
    Rule { any: &["saved moving parts are no longer found in your model", "no longer fits your body roles", "no longer fit your body roles"], all: &[],
        cause: "Some choices saved on Prepare model no longer fit your model: a moving part, or a bone that follows a body joint. Either body roles were changed after you saved them, or this version of the app reads the model's moving parts differently from the version you saved them with.",
        steps: &["Open Prepare model and click Check for problems.",
                 "Click the button next to each item: Refresh the matches (the same as Refresh suggestions using my roles on the Joint matches tab) or Use the detected groups (also on the Moving parts tab). Your body roles stay as you chose them.",
                 "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // A saved match makes a parallel leg joint (a second leg chain, or a bone that
    // takes a leg joint's whole rotation in the source rig) follow another joint
    // (algorithms.rs review, retarget.py rest_maps). A saved preparation reopened
    // from before the rig's rotation links were read reaches the conversion first.
    Rule { any: &["is a parallel leg joint of", "must use the same joint as"], all: &[],
        cause: "A saved joint match makes a leg bone of your model follow another joint than the leg joint it moves with in your rig (for example a model's extra thigh or knee bone that copies the leg joint, saved while it followed the pelvis).",
        steps: &["Open Prepare model, open Model file & orientation at the top and click Load and check only: your model is checked again and those leg bones are matched to their leg joints.",
                 "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // A saved match keeps twins of the arm bones (bones that carry the arm's skin
    // beside the arm bones) on another joint (leg_chains::arm_twins_message in the
    // review, retarget.py rest_maps in a Blender run).
    Rule { any: &["carry the skin of the arms but follow another joint"], all: &[],
        cause: "Some bones of your model carry the skin of its arms but a saved joint match makes them follow another joint (for example the shoulder), so the arms would stay behind while the hands go with the hero's. They start at the arm's joints beside the arm bones.",
        steps: &["Open Prepare model and click Check for problems.",
                 "Click Refresh the matches next to the item (the same as Refresh suggestions using my roles on the Joint matches tab): these bones then follow the arms. Your body roles stay as you chose them.",
                 "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // More kept moving-part bones than the limit (deadlock-preparation
    // secondary_bones::too_many_bones_message, also raised by secondary_bones.py
    // inside a Blender run). Older reports and logs hold the earlier sentence that
    // covered this and shared bones together.
    Rule { any: &["the kept moving parts have", "selected physics branches overlap or exceed"], all: &[],
        cause: "The moving parts kept from your model's rig have more bones in total than one model can keep. The message gives the total, the limit and the largest groups.",
        steps: &["Open Prepare model → Moving parts and read the kept bones count under Detected groups.",
                 "Untick the largest groups that matter least to you (the message names the largest ones) until the count is at or under the limit. A part that is left out follows the body and stays still.",
                 "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // More kept groups than automatic motion moves (deadlock-preparation
    // secondary_bones::too_many_groups_message: Prepare model's review, and
    // Analyze as the last check).
    Rule { any: &["automatic motion can move at most"], all: &["moving-part groups"],
        cause: "Automatic motion moves a limited number of moving-part groups, and your model keeps more. Models with many one-bone groups (a sleeve or poncho made of hundreds of loose bones) reach it first. The message gives the count, the limit and the largest families of groups.",
        steps: &["Open Prepare model → Moving parts and read the kept groups count under Detected groups (it counts only the parts chosen on Physics & preview when you chose some there).",
                 "Under Families of groups, click Untick all for the large families that matter least to you (the message names the largest ones), or untick single groups, until the count is at or under the limit. A part that is left out follows the body and stays still.",
                 "Click Prepare model again, then Analyze."],
        action: Some(("Open Prepare model", "prepare")) },
    // Two kept moving parts that share bones (secondary_bones::shared_bones_message,
    // also raised by secondary_bones.py).
    Rule { any: &["share bones, so they cannot both be kept"], all: &[],
        cause: "Two of the kept moving parts contain the same bones, so the app cannot keep both.",
        steps: &["Open Prepare model → Moving parts and untick one of the two groups the message names.",
                 "If the list looks out of date, press Use the detected groups (or Load and check only if you changed the model file).",
                 "Click Prepare model again."],
        action: Some(("Open Prepare model", "prepare")) },
    // Build & install → Installed mods (installed_mods.rs, deadlock-pipeline mod_update.rs).
    Rule { any: &["the game's addons folder was not found"], all: &[],
        cause: "The Deadlock folder chosen in Settings has no game\\citadel\\addons folder: it is not the Deadlock folder itself, or the game was moved.",
        steps: &["Open Settings → Folders and tools and choose the Deadlock folder itself (Deadlock installation), the one that holds the game folder.", "Save settings, then open Build & install → Installed mods again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["could not read the game archive ("], all: &[],
        cause: "The game's own archive (pak01_dir.vpk) chosen in Settings could not be opened (its reader's words are in brackets), so the app cannot compare the installed mods with the game.",
        steps: &["Open Settings → Folders and tools and check Deadlock game archive: pak01_dir.vpk inside game\\citadel, not one of the numbered pak01_000.vpk files.", "If it is right, close Deadlock and let Steam verify the game files, then try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["could not be read as a vpk ("], all: &["click scan again"],
        cause: "A file in the addons folder could not be read as a mod package: it is damaged (a copy that did not finish), held open by another program, or not a VPK.",
        steps: &["Close Deadlock and any mod manager, then click Scan again on Build & install → Installed mods.", "If the file is still not readable, remove it from the addons folder and install that mod again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["and update changes only single-file vpks"], all: &[],
        cause: "Update rewrites a mod in place only when it is one file; this mod is split into several numbered files.",
        steps: &["Open the mod's project (Open its project on its row), build it again on Build & install and install it."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the file is no longer in the addons folder", "this file's identity is not known"], all: &[],
        cause: "The list of installed mods is older than the addons folder: a file was removed, renamed or replaced since the last scan.",
        steps: &["Click Scan again on Build & install → Installed mods, then try again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the label could not be saved"], all: &[],
        cause: "The app keeps the labels of installed mods in a file of its own (vpk-labels.json), and it could not write it.",
        steps: &["Check that the disk is not full, then type the label again.", "If it happens again, click Scan again on Build & install → Installed mods first."],
        action: None },
    Rule { any: &["the project file was not found"], all: &[],
        cause: "The project this mod was built from was moved, renamed or deleted since the mod was installed.",
        steps: &["Click Open… in the top bar and choose the project file where it is now (its name usually ends in .dmb.json)."],
        action: None },
    Rule { any: &["the folder could not be opened"], all: &[],
        cause: "Windows did not open File Explorer at the folder (its words are in the details).",
        steps: &["Open the folder named in the details in File Explorer yourself."],
        action: None },
    // Extras → Sounds: the audio file the user chose (deadlock-components audio_edit.rs `decode`),
    // and game sounds an audio file cannot fill (audio.rs, audio_edit.rs).
    Rule { any: &["the audio file is empty (0 bytes)", "choose wav, mp3, flac, ogg or a compatible vsnd file", "longer than the sound editor can open", "choose an audio file smaller than 128 mib", "the wav is truncated or has an invalid riff size", "this file contains no audio track", "the audio file could not be read as wav, mp3, flac or ogg", "the audio file uses a kind of audio the app cannot decode", "16-million-sample editing limit", "could not read the complete audio", "could not decode the complete audio", "choose mono or stereo audio between 8 khz and 192 khz", "the audio changes sample rate or channels midway through", "audio contains invalid sample values", "this audio has no playable samples", "converted audio is too large"], all: &[],
        cause: "The audio file chosen for this sound cannot be used as it is (the message says why). The app reads WAV, MP3, FLAC and OGG files with one or two channels at 8 to 192 kHz, up to 16 million samples (about three minutes of stereo at 44.1 kHz).",
        steps: &["Open the file in an audio editor (Audacity, for example): make it mono or stereo at 44.1 or 48 kHz, cut it shorter if it is long, and export it again as WAV or MP3.", "On Extras → Sounds, choose the new file for the sound."],
        action: Some(("Open Extras", "extras")) },
    // A file longer than the game's sound with no part chosen (audio_edit.rs `prepare_audio`).
    Rule { any: &["click choose the part that plays to pick which"], all: &[],
        cause: "The game plays this sound for a fixed length, and your file is longer. No part of your file has been chosen yet, so the app does not know which part should play.",
        steps: &["On Extras → Sounds, select the sound and click Choose the part that plays (or Edit the part, volume and fades): drag the frame over the part you want, or click Use the part in the frame.", "Or choose a file no longer than the game's sound.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["this procedural sound container cannot be replaced by one audio file", "this original uses compressed audio. import a compatible authored .vsnd_c", "this legacy compressed sound has codec-specific playback settings", "cannot convert this codec-specific legacy audio contract"], all: &[],
        cause: "This game sound is stored in a way the app cannot fill from an audio file (a sound made of several sounds, or an older compressed kind).",
        steps: &["On Extras → Sounds, replace another sound of the hero instead, or choose a compiled .vsnd_c made for this sound."],
        action: Some(("Open Extras", "extras")) },
    // Extras → Items (items.rs, deadlock-components item_icons.rs).
    Rule { any: &["to see the game's items"], all: &[],
        cause: "The app needs the game's archive to list its items.",
        steps: &["Open Settings and choose the current Deadlock pak01_dir.vpk (in Deadlock\\game\\citadel).", "Save, then open Extras → Items again."],
        action: Some(("Open Settings", "settings")) },
    // Map pictures (deadlock-components map_pictures.rs, map_pictures.rs; switched off).
    Rule { any: &["to see the map pictures"], all: &[],
        cause: "The app needs the game's archive to read the map pictures.",
        steps: &["Open Settings and choose the current Deadlock pak01_dir.vpk (in Deadlock\\game\\citadel).", "Save, then open the map pictures again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the game changed this picture sheet"], all: &[],
        cause: "A game update changed the texture that holds this picture, so the app no longer knows where the picture is on it. The pictures of that texture are locked, so nothing is painted in the wrong place.",
        steps: &["Your other map pictures are not affected.", "Update the app: a newer version may know the changed texture."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["is not in this version's list of map pictures"], all: &[],
        cause: "A saved map picture names a picture this version of the app does not list (it was saved by another version).",
        steps: &["Open Extras and remove that map picture, or open the project in the version of the app that saved it."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["map pictures are not available in this version"], all: &[],
        cause: "This version of the app does not offer map pictures.",
        steps: &["Update the app to a version that offers map pictures."],
        action: None },
    Rule { any: &["stored uncompressed, about four times the game's size"], all: &[],
        cause: "The picture texture was written uncompressed because no picture compiler is set up or the compile did not finish. It works in the game but makes the file about four times larger.",
        steps: &["To keep the game's size, set up the model compiler: choose Reduced CSDK 13 in Settings → Community SDK.", "Open Logs if a compile did not finish, then write the map pictures again."],
        action: Some(("Open Settings", "settings")) },
    // Renamed shop items (deadlock-components item_names.rs, deadlock-project item_names.rs).
    Rule { any: &["the game's item list changed since this mod was built"], all: &[],
        cause: "A game update changed the game's item names files after this mod was built. The mod carries the game's whole list of names, so installing it now would bring back the old list (and leave new items without a name).",
        steps: &["Open Build & install and build the mod again: it is made from the game's current names.", "Then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["renamed items changed since this mod was built"], all: &[],
        cause: "The renamed items in the project are not the ones this build was made with.",
        steps: &["Open Build & install and build again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app cannot rename seasonal items yet"], all: &[],
        cause: "The game keeps the names of seasonal items in a text of their own, and the app does not change that text. The item keeps the game's name; a picture you chose for it is used.",
        steps: &["Open Extras → Items, find the renamed item the message names and remove its row (or switch it off)."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["a renamed item is not in the game's item list now"], all: &[],
        cause: "A saved renamed item names an item the game's names file does not have now (a game update removed or renamed it).",
        steps: &["Open Extras → Items, find the renamed item the message names and remove its row (or switch it off).", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the game's item names were not found beside the game archive", "the game's item names file could not be read and written back exactly"], all: &[],
        cause: "The app makes renamed items from the game's own names files (Deadlock\\game\\citadel\\resource\\localization\\citadel_gc_mod_names), and could not find or read them.",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk (in Deadlock\\game\\citadel); the names folder sits beside it.", "If it is, let Steam verify the game files, then build again.", "To build without renamed items, switch them off in Extras → Items."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["type a name for the item", "an item name is at most", "an item name is one line", "an item name cannot", "an item name has no spaces", "two renamed item rows name the same item", "invalid item in a renamed item row", "item names support at most"], all: &[],
        cause: "A renamed item's new name or row is not one the game's names file can carry.",
        steps: &["Open Extras → Items and change the name: one line of at most 32 characters, without \" \\ < > { } or %, not starting with #.", "Save, then build again."],
        action: Some(("Open Extras", "extras")) },
    // The app's items file (deadlock_pipeline::items_package, items_file.rs;
    // behind deadlock_components::items_file::on): before the hero tags file's
    // rules, whose words some of these lines share.
    Rule { any: &["so the app's item pictures would not show", "so the app's item names would not show", "so it may carry item pictures or item names"], all: &[],
        cause: "The app's items file takes a free number below every loaded file that holds the same item files (or that could not be read), and every number below the file the message names is taken.",
        steps: &["Give the mod the message names a higher number, or remove it from the addons folder: the app does not move or rename other files.", "Then click Apply item changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["so the app's items file has no place"], all: &[],
        cause: "The game loads only the numbers pak02 to pak99 in the addons folder, and every one is taken.",
        steps: &["Remove a mod you no longer use from the addons folder.", "Then click Apply item changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a file the app's items file did not make holds this number", "the app's items file did not read back as it was written", "the game's item names changed while the app's items file was being made"], all: &[],
        cause: "The addons folder or the game's item names changed while the app was writing its items file (another program, a mod manager or a game update), so it stopped without replacing anything that is not its own.",
        steps: &["Wait until Steam and any mod manager are done, then click Apply item changes on Build & install → Installed mods: the app chooses its number from the folder as it is then.", "If it happens again, check that no other program changes the addons folder."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's items file is switched off in a mod manager"], all: &[],
        cause: "A mod manager switched the app's items file off by renaming it, and the app leaves switched-off files alone.",
        steps: &["Switch the app's items file on again in your mod manager, or remove its switched-off copy.", "Then click Apply item changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's items file could not be replaced because the file is in use", "an older copy of the items file could not be removed because the game holds it"], all: &[],
        cause: "The game (or another program) has the app's items file open, so it cannot be replaced or removed now.",
        steps: &["Close the game, then click Apply item changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a file could not go back to its name and stays at"], all: &["items:"],
        cause: "The app had moved a file of the addons folder aside under a private name to check it, and could not put it back because a file of that name appeared meanwhile. Nothing was deleted.",
        steps: &["Open the addons folder. The message gives two names: where the file is now, under a private name, and its own name, which another file has taken meanwhile.", "Keep the one you want under the own name and remove the other, then click Apply item changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["could not be read, so the app's items file was left as it is", "the app's record of the applied item changes could not be", "the app could not keep what it wrote into its items file"], all: &[],
        cause: "The app keeps the item changes applied on this PC in files of its own (items-values.json and items-file.json in its state folder; the message names the file), and one could not be read or written, so the app changed nothing in the addons folder.",
        steps: &["Check that the disk is not full and that the folder in the message can be written, then try again.", "If the message names a file in the addons folder, close the game and check that the file is complete, or remove it."],
        action: None },
    Rule { any: &["these loaded files hold the same item files as the app's items file"], all: &[],
        cause: "Mods of other makers in the addons folder hold some of the same item pictures, or an item names file, as the app's items file. The app never changes them.",
        steps: &["To keep only your own item changes, remove those mods from the addons folder.", "To keep theirs, take your item changes back on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["this build still carries item pictures or item names"], all: &[],
        cause: "This mod was built while the app still put item pictures and item names into the hero mod. The app now applies item changes on this PC in its own items file, so a hero mod no longer carries them.",
        steps: &["Open Build & install and build the mod again, then install the new build: its item changes go into the items file."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["this number is taken by the app's items file"], all: &[],
        cause: "The app's items file uses this number in the addons folder, and a mod never replaces it.",
        steps: &["Open Build & install and choose another number for this mod, then install again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["save the item pack outside the game's addons folder"], all: &[],
        cause: "An item pack is a file to give away, so the app does not write it into the game's addons folder.",
        steps: &["Choose another folder, such as Documents, and make the pack again."],
        action: None },
    Rule { any: &["name the item pack paknn_dir.vpk"], all: &[],
        cause: "The game loads only files named pakNN_dir.vpk with a two-digit number from 02 to 99, so an item pack under another name would not show in the game.",
        steps: &["Make the pack again and keep a name such as pak50_dir.vpk.", "Tell the person you give it to that they may change the number, but not the rest of the name."],
        action: None },
    Rule { any: &["there is nothing to put into an item pack"], all: &[],
        cause: "An item pack holds the item changes applied on this PC, and none is applied now.",
        steps: &["Open Extras → Items in a project with item changes and click Apply item changes, then make the pack again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["which the items file does not use"], all: &[],
        cause: "The game stores this item picture in a way only the game's texture compiler can write, and the app writes its items file without it.",
        steps: &["Open Extras → Items and remove this picture from the project (or switch it off).", "Then apply the item changes again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["a stored item picture is missing from the app's state folder", "the game changed this item's picture after the change was applied"], all: &[],
        cause: "The app left this item picture out of its items file: the picture it kept for it is gone, or a game update changed the item's own picture.",
        steps: &["Open the project the message names, go to Extras → Items and click Apply item changes: the picture is made again from your file."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["this item change is not in the app's list of applied item changes"], all: &[],
        cause: "The list on the page is older than the app's record (another window or an install changed it).",
        steps: &["Close and open Build & install → Installed mods again to see the list as it is now."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["this version of the app does not apply item changes on this pc", "the app's items file goes into its game/citadel/addons folder"], all: &[],
        cause: "The app applies item changes on this PC in a file of its own in the game's addons folder, and it cannot do so now (the message says why).",
        steps: &["Open Settings and check that the Deadlock folder is set and holds game\\citadel\\addons."],
        action: Some(("Open Settings", "settings")) },
    // The app's map textures file (deadlock_pipeline::map_package,
    // map_textures_file.rs; behind deadlock_components::map_pictures::on): before
    // the hero tags file's rules, whose words some of these lines share.
    Rule { any: &["so the app's map pictures would not show", "so it may carry map pictures"], all: &[],
        cause: "The app's map textures file takes a free number below every loaded file that holds the same picture sheets (or that could not be read), and every number below the file the message names is taken.",
        steps: &["Give the mod the message names a higher number, or remove it from the addons folder: the app does not move or rename other files.", "Then click Apply map texture changes on Build & install → Installed mods (or on a project's Map textures tab)."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["so the app's map textures file has no place"], all: &[],
        cause: "The game loads only the numbers pak02 to pak99 in the addons folder, and every one is taken.",
        steps: &["Remove a mod you no longer use from the addons folder.", "Then click Apply map texture changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a file the app's map textures file did not make holds this number", "the app's map textures file did not read back as it was written"], all: &[],
        cause: "The addons folder changed while the app was writing its map textures file (another program, a mod manager or a game update), so it stopped without replacing anything that is not its own.",
        steps: &["Wait until Steam and any mod manager are done, then click Apply map texture changes on Build & install → Installed mods: the app chooses its number from the folder as it is then.", "If it happens again, check that no other program changes the addons folder."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's map textures file is switched off in a mod manager"], all: &[],
        cause: "A mod manager switched the app's map textures file off by renaming it, and the app leaves switched-off files alone.",
        steps: &["Switch the app's map textures file on again in your mod manager, or remove its switched-off copy.", "Then click Apply map texture changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's map textures file could not be replaced because the file is in use", "an older copy of the map textures file could not be removed because the game holds it"], all: &[],
        cause: "The game (or another program) has the app's map textures file open, so it cannot be replaced or removed now.",
        steps: &["Close the game, then click Apply map texture changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a file could not go back to its name and stays at"], all: &["map textures:"],
        cause: "The app had moved a file of the addons folder aside under a private name to check it, and could not put it back because a file of that name appeared meanwhile. Nothing was deleted.",
        steps: &["Open the addons folder. The message gives two names: where the file is now, under a private name, and its own name, which another file has taken meanwhile.", "Keep the one you want under the own name and remove the other, then click Apply map texture changes on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["so the app's map textures file was left as it is", "the app's record of the applied map texture changes could not be", "the app could not keep what it wrote into its map textures file"], all: &[],
        cause: "The app keeps the map texture changes applied on this PC in files of its own (map-textures-values.json and map-textures-file.json in its state folder; the message names the file), and one could not be read or written, so the app changed nothing in the addons folder.",
        steps: &["Check that the disk is not full and that the folder in the message can be written, then try again.", "If the message names a file in the addons folder, close the game and check that the file is complete, or remove it."],
        action: None },
    Rule { any: &["these loaded files hold the same map pictures as the app's map textures file"], all: &[],
        cause: "Mods of other makers in the addons folder hold some of the same picture sheets as the app's map textures file. The app never changes them.",
        steps: &["To keep only your own map pictures, remove those mods from the addons folder.", "To keep theirs, take your map pictures back on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["this number is taken by the app's map textures file"], all: &[],
        cause: "The app's map textures file uses this number in the addons folder, and a mod never replaces it.",
        steps: &["Open Build & install and choose another number for this mod, then install again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["save the map texture pack outside the game's addons folder"], all: &[],
        cause: "A map texture pack is a file to give away, so the app does not write it into the game's addons folder.",
        steps: &["Choose another folder, such as Documents, and make the pack again."],
        action: None },
    Rule { any: &["name the map texture pack paknn_dir.vpk"], all: &[],
        cause: "The game loads only files named pakNN_dir.vpk with a two-digit number from 02 to 99, so a map texture pack under another name would not show in the game.",
        steps: &["Make the pack again and keep a name such as pak50_dir.vpk.", "Tell the person you give it to that they may change the number, but not the rest of the name."],
        action: None },
    Rule { any: &["there is nothing to put into a map texture pack"], all: &[],
        cause: "A map texture pack holds the map pictures applied on this PC, and none is applied now.",
        steps: &["Open Extras → Map textures in a project with map pictures and click Apply map texture changes, then make the pack again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["a stored map picture is missing from the app's state folder"], all: &[],
        cause: "The app left this map picture out of its map textures file: the copy of your picture it kept is gone.",
        steps: &["Open the project the message names, go to Extras → Map textures and click Apply map texture changes: the picture is kept again from your file."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the picture of a map texture change could not be read"], all: &[],
        cause: "A picture file of the project's map pictures was moved, deleted or cannot be opened, so nothing was applied.",
        steps: &["Open Extras → Map textures, choose the picture again for the row the message names (or remove the row), then click Apply map texture changes."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["this map picture is not in this version of the app"], all: &[],
        cause: "Where the game shows this picture is not checked yet, so it is not in this version of the app and is never painted.",
        steps: &["Your other map pictures are not affected.", "Remove the row on Extras → Map textures, or keep it for a later version: this picture is not in this version."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["this map texture change is not in the app's list of applied map texture changes"], all: &[],
        cause: "The list on the page is older than the app's record (another window or an install changed it).",
        steps: &["Close and open Build & install → Installed mods again to see the list as it is now."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a map picture is changed only once in a project", "choose a png or jpeg picture for the map picture", "a map picture fills its frame with fit, fill or stretch", "a project changes at most 256 map pictures", "a map picture is named by its id in the app's list of map pictures"], all: &[],
        cause: "A row of the project's map pictures is not one the app can apply (the message says why).",
        steps: &["Open Extras → Map textures and fix the row: one row per picture, a PNG or JPEG picture file, and Fit, Fill or Stretch.", "A project changes at most 256 map pictures; if a row names a picture the list does not have, remove the row."],
        action: Some(("Open Extras", "extras")) },
    // The hero's name picture (deadlock-components name_pictures.rs,
    // deadlock-project name_pictures.rs).
    Rule { any: &["the name picture holds a picture inside it"], all: &[],
        cause: "The SVG file chosen for the hero's name picture holds a picture (embedded or linked). The game draws only the vector shapes of a name picture, so the lettering would not show.",
        steps: &["Export the lettering again as vector shapes only: text turned into paths, no embedded or linked picture (in Inkscape: Path → Object to Path; a traced picture works too, with Path → Trace Bitmap).", "Open the Select screen page and choose the new file for the name picture."],
        action: Some(("Open Select screen", "select:name")) },
    // The file of the name picture is gone (name_pictures.rs `read_svg`). Before the general missing-file rule.
    Rule { any: &["os error 2)", "os error 3)"], all: &["your name picture ", "could not be used"],
        cause: FILE_GONE, steps: &["On the Select screen page, open Name picture.", FILE_BACK, "Analyze and build again."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the name picture is not an svg file", "the name picture holds a script", "the name picture's file is larger than", "the name picture has no size"], all: &[],
        cause: "The SVG file chosen for the hero's name picture cannot be used as it is (the message says why).",
        steps: &["Export the lettering again as a plain SVG: vector shapes only (text turned into paths), no pictures inside it, no scripts, no links to other files, no animation, under 2 MB, with a viewBox or a width and height in pixels.", "Open the Select screen page and choose the new file for the name picture."],
        action: Some(("Open Select screen", "select:name")) },
    // A PNG chosen for the name picture, traced into shapes (deadlock-components name_trace.rs).
    Rule { any: &["the png has no lettering the app can trace", "the png could not be traced", "the png traces into more shapes than a name picture can hold"], all: &[],
        cause: "The PNG chosen for the hero's name picture could not be turned into vector shapes the game can draw (the message says why). The app traces the lettering by its opacity, or by its brightness in a picture without transparency.",
        steps: &["Use plain lettering in one colour on a transparent background (or on a plain background of a clearly lighter or darker colour), without texture, noise or photo detail.", "Open the Select screen page and choose the PNG again, or choose an SVG of the lettering instead."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the png is larger than the app can trace"], all: &[],
        cause: "The PNG chosen for the hero's name picture is larger than the app reads (over 64 megapixels or a file over 512 MiB).",
        steps: &["Save the picture smaller in your drawing program: about 4096 pixels on its longer side is plenty for a name picture.", "Open the Select screen page and choose the smaller PNG."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the png could not be read as a picture"], all: &[],
        cause: "The file chosen for the hero's name picture could not be read as a picture: it is damaged, not a PNG although it is named .png, or a kind of PNG the app does not read (an animated one).",
        steps: &["Open the picture in your drawing program and save the picture again as a PNG (one still picture).", "Open the Select screen page and choose the new PNG, or choose an SVG of the lettering instead."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the chosen name picture cannot be opened"], all: &[],
        cause: "The app opens only a file chosen by its full path on a drive, never a shortcut or link to it.",
        steps: &["Open the Select screen page and choose the file itself (where the shortcut or link points)."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["cannot replace the hero's name picture yet"], all: &[],
        cause: "The project holds a replaced name picture, which this version of the app does not write yet.",
        steps: &["Open the Select screen page and remove the name picture.", "Build again."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the name picture row does not name this hero's name picture", "the game names no name picture for this hero", "a name picture row names one of the game's name pictures", "a name picture row needs an svg file", "invalid original name picture fingerprint", "a hero has one name picture to replace", "a name picture's size is a share from"], all: &[],
        cause: "The saved name picture does not fit the project's hero (the hero changed, or the game no longer names that picture), or its row is not one the app can read.",
        steps: &["Check that the project's hero is the one you want and that Settings points at the current Deadlock pak01_dir.vpk.", "Open the Select screen page, remove the name picture and choose your SVG file again.", "Build again."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the game's name picture is stored in a way this version", "the written name picture did not read back"], all: &[],
        cause: "The game's name picture file is not laid out the way the app writes it (a game update may have changed it), so the app did not replace it.",
        steps: &["Open the Select screen page and remove the name picture, then build again to keep the game's lettering.", "Let Steam verify the game files if the game was just updated."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the game's name picture changed after your picture was chosen"], all: &[],
        cause: "A game update changed the game's name picture after you chose yours. The saved picture still belongs to the old one, so loading the assets again is not enough.",
        steps: &["Open Extras and click Reload assets.", "Open the Select screen page, choose Name picture and click Keep my replacement. Or choose your SVG file again.", "Analyze and build again."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the game's name picture changed since this mod was built", "the name picture changed since this mod was built"], all: &[],
        cause: "The game's name picture or your replacement changed after this mod was built, so the package is not the build of the project as it is now.",
        steps: &["Open Build & install and build the mod again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    // The hero's tags on the select screen (deadlock-components hero_tags.rs,
    // deadlock-project hero_tags.rs, hero_tags.rs).
    // The app's shared package for hero tags (deadlock_pipeline::shared_package):
    // install errors and the install's line about the tags.
    Rule { any: &["a mod built by an earlier version of the app that carries the game's hero text itself"], all: &[],
        cause: "Mods built by earlier versions of the app carry the game's hero text themselves; the game shows the hero text of the lowest-numbered package that carries it. The mod the message names stands in front of the app's shared package and every number below it is taken, so the tag words of your other mods cannot show.",
        steps: &["Open the project of the mod the message names, build that mod again and install it over the same file (Replace an existing installed VPK at the selected slot): a build of this version no longer carries the hero text.", "Then the shared package is written again on that install, with the tag words of every mod."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["no free number in the addons folder is lower than"], all: &[],
        cause: "The game shows the hero text and the style files of the lowest-numbered package that carries them. A mod with a lower number carries the game's hero text or one of its style files for the hero tags, the ability icons or the hero's name (or could not be read), and every number below it is taken, so the app's shared package has no place below it.",
        steps: &["Give the mod the message names a higher number, or remove it from the addons folder: the app does not move or rename other files.", "Then click Rebuild the tags file on Build & install → Installed mods: the shared package is written again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["every number from pak02 to pak99 is taken in the addons folder"], all: &[],
        cause: "The game loads only the numbers pak02 to pak99 in the addons folder, and every one is taken.",
        steps: &["Remove a mod you no longer use from the addons folder.", "Then click Rebuild the tags file on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a file the app's shared package did not make holds this number", "the app's shared package takes a number from pak02 to pak99", "the app's shared package did not read back as it was written", "the game's hero text changed while the app's shared package was being made", "the game's style files changed while the app's shared package was being made"], all: &[],
        cause: "The addons folder, the game's hero text or its style files changed while the app was writing its shared package for hero tags (another program, a mod manager or a game update), so it stopped without replacing anything that is not its own.",
        steps: &["Wait until Steam and any mod manager are done, then click Rebuild the tags file on Build & install → Installed mods: the app chooses its number from the folder as it is then.", "If it happens again, check that no other program changes the addons folder."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["switched off in a mod manager holds this number", "switched off in a mod manager, so the app leaves it alone"], all: &[],
        cause: "A mod manager switched the app's shared package for hero tags off by renaming it, and the app leaves switched-off files alone.",
        steps: &["Switch the app's shared package on again in your mod manager, or remove its switched-off copy.", "Then click Rebuild the tags file on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's shared package could not be replaced because the file is in use", "could not be removed because the game holds it"], all: &[],
        cause: "The game (or another program) has the app's shared package for hero tags open, so it cannot be replaced or removed now.",
        steps: &["Close the game, then click Rebuild the tags file on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["a file could not go back to its name and stays at"], all: &[],
        cause: "The app had moved a file of the addons folder aside under a private name to check it, and could not put it back because a file of that name appeared meanwhile. Nothing was deleted.",
        steps: &["Open the addons folder. The message gives two names: where the file is now, under a private name, and its own name, which another file has taken meanwhile.", "Keep the one you want under the own name and remove the other, then click Rebuild the tags file on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["could not be read, so the app's shared package was left as it is"], all: &[],
        cause: "The app could not read something it needs (named in the message) to know which tag words the installed mods bring, so it changed nothing in the addons folder.",
        steps: &["If the message names a file in the addons folder, close the game and check that the file is complete, or remove it.", "If it names the game's hero text or definitions, let Steam verify the game files.", "If it names the app's install records or its record of its shared package, move that file away.", "Then click Rebuild the tags file on Build & install → Installed mods."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's package now comes before the hero text of"], all: &[],
        cause: "The game shows only one package's hero text, the lowest-numbered one. The app's shared package comes before the files the message names, so their own hero text (their tag words and other texts) is not shown.",
        steps: &["To see that mod's hero text instead, remove the hero tags from your mods of this app, or remove that mod: the two cannot both show."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["this build still carries the hero text"], all: &[],
        cause: "This mod was built by an older version of the app, which put the game's whole hero text into the mod. The game shows only one package's copy of that text, so the app now writes the tag words of all its mods into one shared package of its own.",
        steps: &["Open Build & install and build the mod again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["this number is taken by the app's shared package for hero tags"], all: &[],
        cause: "The app's shared package for hero tags uses this number in the addons folder, and a mod never replaces it.",
        steps: &["Open Build & install and choose another number for this mod, then install again."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the app's saved hero tag values could not be read", "the app's hero tag values could not be saved", "the app could not keep what it wrote"], all: &[],
        cause: "The app keeps the tag words of the mods it installs in a file of its own (shared-values.json, named in the message), and that file could not be read or written.",
        steps: &["Check that the disk is not full and that the folder in the message can be written, then install again.", "If the file is damaged, move it away and install again: each mod's tag words come back when it is installed again."],
        action: None },
    Rule { any: &["the app's list of mods whose hero tags were reset could not be"], all: &[],
        cause: "The app keeps the mods whose hero tags were reset to the game's in a file of its own (shared-taken-back.json, named in the message), and that file could not be read or written. While it cannot be read, the app changes nothing in the addons folder for hero tags.",
        steps: &["Check that the disk is not full and that the folder in the message can be written, then try again.", "If the file is damaged, move it away: the tag words and colors of every installed mod then apply again, and Reset all to default… on Build & install → Installed mods resets them once more."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the game's hero text changed since this mod was built"], all: &[],
        cause: "A game update changed the hero's tags in the game's data after this mod was built, so the mod's tag words no longer name the hero's tags.",
        steps: &["Open Build & install and build the mod again: it is made from the game's current text.", "Then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["hero tags changed since this mod was built"], all: &[],
        cause: "The hero tags in the project are not the ones this build was made with.",
        steps: &["Open Build & install and build again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the tags of this project's hero cannot be renamed", "a hero tag is not in the game's english hero text now"], all: &[],
        cause: "The game's data gives the project's hero no three tags the app can change now (the message says why), or a game update removed one of them.",
        steps: &["Check that the project's hero is the one you want and that Settings points at the current Deadlock pak01_dir.vpk.", "If the hero has no tags in the game, remove the hero tags from the project (or switch them off) on the Select screen page, under Hero tags.", "Build again."],
        action: Some(("Open Select screen", "select:tags")) },
    Rule { any: &["the game's hero text was not found beside the game archive", "the game's hero text file could not be read and written back exactly", "to see the hero's tags"], all: &[],
        cause: "The app makes the hero's tags from the game's own hero text files (Deadlock\\game\\citadel\\resource\\localization\\citadel_heroes), and could not find or read them.",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk (in Deadlock\\game\\citadel); the text folder sits beside it.", "If it is, let Steam verify the game files, then build again.", "To build without hero tags, switch them off on the Select screen page, under Hero tags."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["type a tag for the hero", "a hero tag is at most", "a hero tag is one line", "a hero tag cannot", "a hero tag has no spaces", "two hero tag rows name the same tag", "a hero tag row names tag", "a hero has at most"], all: &[],
        cause: "A hero tag's text or row is not one the game's hero text can carry.",
        steps: &["Open Select screen → Hero tags and change the tag: one line of at most 24 characters, without \" \\ < > { } or %, not starting with #.", "Save, then build again."],
        action: Some(("Open Select screen", "select:tags")) },
    // The colors of the hero's tags and ability icons (deadlock-project hero_colors.rs).
    Rule { any: &["a tag or icon color is # followed by six hexadecimal digits"], all: &[],
        cause: "A color of the hero's tags or ability icons in the project is not one the game's style files can carry.",
        steps: &["Open Select screen and choose the color again, or choose Game color.", "A color written by hand is # and six digits from 0 to 9 and a to f, such as #1a2b3c.", "Save, then build again."],
        action: Some(("Open Select screen", "select:tags")) },
    // The game's style files the colors are written into (deadlock-components hero_styles.rs).
    Rule { any: &["the game's style file for the hero tags or ability icons is stored in a way"], all: &[],
        cause: "The app writes the colors into the game's own style files for the hero tags and ability icons, and the file in the game archive is not laid out as the app expects (a game update may have changed it, or the file is damaged).",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk.", "Let Steam verify the game files, then try again.", "If it happens again, a newer version of the app may be needed: until then choose Game color for the tags and ability icons."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the game's style file has no rule for this hero's colors"], all: &[],
        cause: "The game's style files hold no rule for this hero's colors, and no other rule the app could place a new one after, so a game update may have changed them.",
        steps: &["Open Select screen and choose Game color for this hero's tags and ability icons.", "Let Steam verify the game files; if it happens again, a newer version of the app may be needed."],
        action: Some(("Open Select screen", "select:tags")) },
    // The colors in a build and an install (deadlock-components hero_tags.rs, hero_styles.rs).
    Rule { any: &["cannot apply the colors of the hero's tags and ability icons yet"], all: &[],
        cause: "The project holds colors for the hero's tags or ability icons, which this version of the app does not apply yet (the project was saved by a version that does).",
        steps: &["Open the project in the version of the app that saved the colors and set each one back to Game color on the Select screen page, or build it with that version.", "Build again."],
        action: Some(("Open Select screen", "select:tags")) },
    Rule { any: &["the colors of this project's hero cannot be set"], all: &[],
        cause: "The app finds the hero's colors through the game's hero definitions, and none of the enabled heroes there loads this project's hero model (or the definitions could not be read).",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk.", "Check that the project's hero is one the game has now.", "Build again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the tag or icon colors changed since this mod was built"], all: &[],
        cause: "The colors of the hero's tags or ability icons in the project are not the ones this package was built with.",
        steps: &["Open Build & install and build again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the game's hero definitions changed since this mod was built"], all: &[],
        cause: "A game update changed which heroes load this project's hero model after the mod was built, so its colors may not reach the right hero.",
        steps: &["Open Build & install and build the mod again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    // The hero's name area (deadlock-project name_area.rs, deadlock-components name_area.rs).
    Rule { any: &["a name area value is outside what the game is known to show"], all: &[],
        cause: "A value of the hero's name area in the project lies outside the ends the app offers.",
        steps: &["Open Select screen and choose a ready-made area, or Game's area, or move the sliders under Fine-tune the numbers.", "Save, then build again."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the game's style file for the hero's name is stored in a way"], all: &[],
        cause: "The app writes the name area into the game's own style files for the hero's name and the select screen, and the file in the game archive is not laid out as the app expects (a game update may have changed it, or the file is damaged).",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk.", "Let Steam verify the game files, then try again.", "If it happens again, a newer version of the app may be needed: until then choose Game's area for the name."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the game's style file for the hero's name has no rule to add"], all: &[],
        cause: "The game's style files hold no rule the app could add this hero's name area after, so a game update may have changed them.",
        steps: &["Open Select screen and choose Game's area for this hero's name.", "Let Steam verify the game files; if it happens again, a newer version of the app may be needed."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the name area of this project's hero cannot be set"], all: &[],
        cause: "The app finds the hero's name area through the game's hero definitions, and none of the enabled heroes there loads this project's hero model (or the definitions could not be read).",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk.", "Check that the project's hero is one the game has now.", "Build again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["the name area changed since this mod was built"], all: &[],
        cause: "The hero's name area in the project is not the one this package was built with.",
        steps: &["Open Build & install and build again, then install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["cannot apply a larger or moved name area yet"], all: &[],
        cause: "The project holds a larger or moved name area, which this version of the app does not apply yet (the project was saved by a version that does).",
        steps: &["Open the project in the version of the app that saved the area and choose Game's area on the Select screen page, or build it with that version.", "Build again."],
        action: Some(("Open Select screen", "select:name")) },
    Rule { any: &["the item list is not loaded", "since the items were loaded"], all: &[],
        cause: "The game's items were read before the game files changed, or not read yet.",
        steps: &["Open Extras → Items and click Reload assets.", "Select the item again, check your picture, then build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the game's item icon changed after your picture was chosen"], all: &[],
        cause: "A game update changed the game's file after you chose this replacement. The saved replacement still belongs to the old file, so loading the assets again is not enough.",
        steps: &["Open Extras → Items and click Reload assets.", "Turn on Changed only, select the item marked Changed by a game update and click Keep my replacement. Or click Remove replacement and add your picture to the item again.", "Then repeat the step that stopped: Apply item changes, or Analyze and build."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["is not one of the game's item icons now"], all: &[],
        cause: "This picture is no longer one of the game's item icons (a game update removed or renamed it, or it is an older item icon the app no longer offers), so a saved item icon points at a picture that cannot be built.",
        steps: &["Open Extras → Items and click Reload assets.", "Turn on Changed only, remove the replacement the build names, and add your picture to the item again.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the game's item list could not be read"], all: &[],
        cause: "The game archive chosen in Settings has no readable item definitions.",
        steps: &["Open Settings and check that the game archive is the current Deadlock pak01_dir.vpk.", "If it is, let Steam verify the game files, then click Reload assets in Extras → Items."],
        action: Some(("Open Settings", "settings")) },
    // A row of the extras that Analyze and the build refuse (deadlock-components service.rs, icons.rs,
    // resources.rs); the message names the row (row_names.rs).
    Rule { any: &["add a source file for each enabled character replacement"], all: &["integrity check failed: animation "],
        cause: "A replacement that is switched on has no file of yours, so the build has nothing to put in the place of the game's file.",
        steps: &[FIND_OTHER_ROW, "Choose a file for it, switch it off, or remove it.", "Analyze and build again."],
        action: Some(("Open Motion", "motion:others")) },
    Rule { any: &["add a source file for each enabled character replacement"], all: &[],
        cause: "A replacement that is switched on has no file of yours, so the build has nothing to put in the place of the game's file.",
        steps: &[FIND_ROW, "Choose a file for it, switch it off, or remove it.", "Analyze and build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["choose which hero asset to replace"], all: &["integrity check failed: animation "],
        cause: "A replacement that is switched on does not say which file of the game it replaces, so the build does not know where it goes.",
        steps: &[FIND_OTHER_ROW, "Choose the game clip it replaces, switch it off, or remove it.", "Analyze and build again."],
        action: Some(("Open Motion", "motion:others")) },
    Rule { any: &["choose which hero asset to replace"], all: &[],
        cause: "A replacement that is switched on does not say which file of the game it replaces, so the build does not know where it goes.",
        steps: &[FIND_ROW, "Select it and click Choose destination to pick the game's file it replaces, or click Remove replacement.", "Analyze and build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["choose an image discovered for the selected hero", "select a discovered audio target for the current hero", "select a discovered effects target for the current hero"], all: &[],
        cause: "The game's file this replacement was made for is not one of this hero's files now: a game update removed or renamed it, or the project's hero changed.",
        steps: &["Open Extras and click Reload assets.", FIND_ROW, "Select it and click Choose destination to pick the game's file it replaces, or click Remove replacement.", "Analyze and build again."],
        action: Some(("Open Extras", "extras")) },
    // An animation row of a clip that is not the hero's (motion.rs): the lists of the two pages show only
    // the hero's own clips, so the row is always under Other saved rows of the Motion page.
    Rule { any: &["choose an animation belonging to the selected hero"], all: &[],
        cause: "This row replaces an animation that is not one of this hero's: the project's hero was changed after the row was made, or a game update removed or renamed the animation.",
        steps: &[FIND_OTHER_ROW, "Click Remove. Or keep the row and choose one of this hero's animations as its game destination.", "Analyze and build again."],
        action: Some(("Open Motion", "motion:others")) },
    Rule { any: &["this game asset changed since selection", "the game image changed after selection"], all: &[],
        cause: "A game update changed the game's file after you chose this replacement. The saved replacement still belongs to the old file, so loading the assets again is not enough.",
        steps: &["Open Extras and click Reload assets.", FIND_ROW, KEEP_ROW, "Analyze and build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["add a picture for each item icon you replace", "replaced both in extras → icons and in extras → items", "two enabled item icon replacements use the same picture"], all: &[],
        cause: "A saved item icon needs a change before the build.",
        steps: &["Open Extras → Items and turn on Changed only.", "Give every replaced item a picture, or remove the ones you do not want. A picture can be replaced in Icons or in Items, not in both.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    // A picture row whose file is not an image (icons.rs PICTURE_NOT_READABLE, at
    // Analyze and at build; for example a text file renamed to .png).
    Rule { any: &["a replacement picture is not a png or jpeg image the app can read", "the image format could not be determined"], all: &[],
        cause: "A file chosen as a replacement picture is not a PNG or JPEG image the app can read. It may be another kind of file with a .png or .jpg name.",
        steps: &[FIND_PICTURE, "Choose a real PNG or JPEG image for it, or remove that replacement.", "Analyze and build again."],
        action: Some(("Open Extras", "extras")) },
    // A clip, sound or effect row whose file is gone: "Sound …: C:\\…: … (os error 2)". Before the
    // general missing-file rule, which speaks of Settings and the model file.
    Rule { any: &["os error 2)", "os error 3)"], all: &["integrity check failed: animation "],
        cause: FILE_GONE, steps: &[FIND_CLIP, FILE_BACK, "Analyze and build again."], action: Some(("Open Motion", "motion")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["integrity check failed: sound "],
        cause: FILE_GONE, steps: &[FIND_ROW, FILE_BACK, "Analyze and build again."], action: Some(("Open Extras", "extras")) },
    Rule { any: &["os error 2)", "os error 3)"], all: &["integrity check failed: effect "],
        cause: FILE_GONE, steps: &[FIND_ROW, FILE_BACK, "Analyze and build again."], action: Some(("Open Extras", "extras")) },
    // A picture row whose file is gone (icons.rs `picture`, at Analyze and at build:
    // "The replacement picture … could not be used: …: … (os error 2)"). Before the
    // general missing-file rule, which speaks of Settings and the model file. The
    // row is on Select screen or in Extras; the first step says where.
    Rule { any: &["os error 2)", "os error 3)"], all: &["the replacement picture", "could not be used"],
        cause: "A picture you chose as a replacement is not where it was: the file was moved, renamed or deleted. The project remembers where the picture is; it does not keep a copy.",
        steps: &[FIND_PICTURE, "Choose the picture again, or remove that replacement to keep the game's picture.", "Keep replacement pictures in a folder you do not clean out, for example the project's folder, then build again."],
        action: Some(("Open Extras", "extras")) },
    // Effect edits at build (deadlock-components effect_build.rs).
    Rule { any: &["an edited effect is no longer one of this hero's effects"], all: &[],
        cause: "A game update removed or renamed an effect you edited, so the saved edit points at an effect the game no longer has.",
        steps: &["Open Extras and click Reload assets.", "Open Effects, find the effect named in the message (it may have a new name), and edit it again or remove the old edit.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the game's files of an edited effect changed", "effect edits changed. rebuild before installing"], all: &[],
        cause: "The game's effect files, or your effect edits, changed after this mod was built, so the built files no longer match.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    // Ability objects (Extras → Objects; deadlock-components ability_objects.rs,
    // deadlock-preparation ability_object.rs, deadlock-pipeline ability_objects.rs, objects.rs).
    Rule { any: &["ability objects are compiled only with reduced csdk 13"], all: &[],
        cause: "Ability objects are compiled with the model compiler of Reduced CSDK 13 (or a later Community SDK); the setup chosen in Settings is another one.",
        steps: &["Open Settings and choose the Reduced CSDK 13 folder as the Community SDK.", "Leave the model compiler on Auto (or choose Compile models with Reduced CSDK 13) and save.", "Build again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["to see the hero's ability objects", "ability objects are prepared with blender"], all: &[],
        cause: "The app needs the game's archive to list the hero's ability objects, and Blender to prepare your file for one.",
        steps: &["Open Settings and choose the current Deadlock pak01_dir.vpk (in Deadlock\\game\\citadel) and blender.exe.", "Save, then open Extras → Objects again."],
        action: Some(("Open Settings", "settings")) },
    // The program chosen as Blender (preparation.rs blender_step_failed), for objects and for clips made from an animation.
    // Before the rules of Blender: the details hold what the program answered.
    Rule { any: &["the program chosen as blender in settings"], all: &[],
        cause: "The app needs Blender for this step. The program that Settings names as Blender does not start, or is another program, so the step was not done.",
        steps: &["Open Settings → Folders and tools.", r"At Blender executable, choose blender.exe in the folder Blender is installed in, for example C:\Program Files\Blender Foundation\Blender 5.2\blender.exe, or click Detect tools.", "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["this ability object cannot be replaced"], all: &[],
        cause: "The game model this ability object row replaces is no longer one the app can replace for this hero (a game update changed it, or the row is for another hero).",
        steps: &["Open Extras → Objects and click Reload assets.", "Remove the row the message names, or choose the object again from the list.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    // Before the next rule: the object's view gives both sentences.
    Rule { any: &["a file that this ability object's model uses is not there"], all: &[],
        cause: "Your ability object's model keeps a part of itself in the file named in the message: its shapes (.bin) or a picture. That file is not there: it was moved, renamed or deleted, or it was not copied together with the model.",
        steps: &["Put the file back at the place the message names. Or export the object again (a .glb keeps everything in one file), open Extras → Objects and choose it there.", "If the object is then said to be not prepared, select it in Extras → Objects and click Prepare it again.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["ability object's file is not prepared"], all: &[],
        cause: "An ability object needs its file prepared before the build. This one was never prepared, was changed since, or is not where it was.",
        steps: &["Open Extras → Objects and select the object named in the message.", "If it says File not found, your file was moved, renamed or deleted: put it back where it was, or click Change file… and choose it where it is now.", "If your file is there but is not prepared, or changed since, click Prepare it again. The button comes with the object's view: click Show this object first where the view still has that button.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["an ability object comes from a blender, fbx, glb or gltf file", "choose a file for each enabled ability object"], all: &[],
        cause: "An ability object that is switched on needs a model file of yours, in a format the app can prepare.",
        steps: &["Open Extras → Objects and select the object named in the message.", "Click Choose file… (Change file… where it has one) and choose a Blender, FBX, GLB or glTF file: the app prepares it at once. Or click Remove to keep the game's object.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    // Preparing the object's file (staging in source.rs, then ability_object.py;
    // the words of the staging and of Blender 5.3 when a file cannot be read:
    // .blend, FBX, glTF and GLB).
    Rule { any: &["has no visible mesh object to use as the ability object", "has no polygons to use as the ability object", "the prepared object has no points", "the prepared object has no meshes"], all: &[],
        cause: "The file you chose for the ability object has no visible mesh with faces to use: it holds only empties, armatures, curves or hidden objects, or meshes without polygons.",
        steps: &["In Blender, make the object a visible mesh with faces: show it, enable it for rendering, and convert a curve or text to a mesh (Object → Convert → Mesh).", "Save the file (or export it again), then choose it again in Extras → Objects."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["invalid normal on "], all: &["the object's file could not be prepared"],
        cause: "A mesh of your file has a point without a direction, so it cannot be lit there. This happens with smooth shading where two faces lie back to back on the same points, for example a sheet that was doubled to be seen from both sides, or where a face has no area because its corners lie on one line. The mesh is named under Technical details.",
        steps: &["In Blender, select that mesh and choose Object → Shade Flat. To keep it smooth, delete the faces without area and one of each two faces that lie on each other; a sheet that needs two sides can then get a thickness with the Solidify modifier.", "Save the file (or export it again), then choose it again in Extras → Objects."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["missing or escaping gltf dependency"], all: &["the object's file could not be prepared"],
        cause: "The glTF file (.gltf) names a data or image file that is not beside it (or lies outside its folder), so it cannot be read.",
        steps: &["Keep the .gltf together with its .bin and image files in one folder, or export the object again as one .glb file.", "Choose the file again in Extras → Objects."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["file format is not supported", "failed to read blend file", "not a blend file", "ascii fbx files are not supported", "couldn't open file", "bad gltf", "bad glb", "invalid glb", " at line "], all: &["the object's file could not be prepared"],
        cause: "Blender could not open the file you chose for the ability object: it is damaged or incomplete (a download or copy that did not finish), or it is not really the kind of file its name says (an ASCII FBX, for example, which Blender does not read).",
        steps: &["Open the file in Blender yourself to see whether it loads. If it does not, export or download it again.", "For an FBX, export it again as a binary FBX; for a glTF, export a .glb.", "Choose the file again in Extras → Objects."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["the game's ability object changed since this build", "ability objects changed. rebuild before installing"], all: &[],
        cause: "The game's object, or your ability object rows, changed after this mod was built, so the built files no longer match.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    // How a model follows an object with several bones (deadlock-components object_follow.rs).
    Rule { any: &["using your file's own skeleton is not offered yet"], all: &[],
        cause: "This ability object row uses your file's own skeleton (Same skeleton), and the app does not offer that way yet.",
        steps: &["Open Extras → Objects and select the object named in the message.", "Under How your model moves, choose In one piece or By parts.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["your file has no armature, so it cannot use the game object's skeleton", "your file's armature has no bone named as the game object's bones", "your file weights a part to a bone the game's object does not have", "part of your file follows no bone"], all: &[],
        cause: "Same skeleton uses your file's own armature and weights, and they do not fit the game object's bones: the armature is missing, its bones are named otherwise, or some points are weighted to other bones or to none.",
        steps: &["In Blender, name your armature's bones exactly as the game object's bones (the message names one) and weight every point to them; then prepare the file again in Extras → Objects.", "Or choose In one piece or By parts under How your model moves: they need no armature.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["your file weights a part to a bone that one of the game object's states does not follow"], all: &[],
        cause: "This ability object shows one of several states (for example whole and broken), and each state follows only some of its bones. Same skeleton uses your file's own weights in every state, and some points are weighted to a bone that one state does not follow.",
        steps: &["In Blender, weight your file only to bones that every state of the object follows (the message names the bone that does not fit); then prepare the file again in Extras → Objects.", "Or choose In one piece or By parts under How your model moves: each state then follows its own bones by itself.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["your model can follow only a bone that carries part of the game object's mesh"], all: &[],
        cause: "A part of your model is set to follow a bone that carries none of the game object's mesh (the message lists the bones that do).",
        steps: &["Open Extras → Objects and select the object.", "Under Your parts (or Follows, in one piece), choose one of the bones the message lists.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    // A row that chose the frame too (deadlock-components object_parts.rs, frame_parts).
    Rule { any: &["replacing the frame as well is not offered for this ability object"], all: &[],
        cause: "This ability object row is set to replace the object's frame too, and the app does not offer that for this object (or not yet).",
        steps: &["Open Extras → Objects and select the object named in the message.", "Under Replace, choose the door only (the object without its frame).", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["with its frame, your model is split between the frame and the parts that move, so it cannot follow in one piece"], all: &[],
        cause: "With the frame chosen too, each part of your file goes either to the frame or to one of the parts that move, so the whole model cannot follow one bone.",
        steps: &["Open Extras → Objects and select the object.", "Under How your model moves, choose By parts (or the same skeleton for a rigged file).", "Or, under Replace, choose the door only.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["no part of your model follows the frame's bone, so the frame would be left empty", "every part of your model follows the frame's bone, so the parts that move would be left empty", "each part of your file is weighted either to the frame's bones or to the bones of the parts that move, never to both"], all: &[],
        cause: "With the frame chosen too, your model is split by the bone each part follows: the frame and the parts that move each need at least one part of their own, and no part may be weighted to both.",
        steps: &["Open Extras → Objects and select the object.", "Under Your parts, let at least one part follow the frame's bone and at least one follow a moving part (the message names the bones).", "With your own skeleton, weight each separate object of your file either to the frame's bones or to the moving parts' bones; then prepare the file again.", "Or, under Replace, choose the door only.", "Build again."],
        action: Some(("Open Extras", "extras:objects")) },
    Rule { any: &["the game's object has no bone that carries its mesh"], all: &[],
        cause: "The game's object has bones, but none of them carries its mesh, so there is nothing for your model to follow.",
        steps: &["Remove this row in Extras → Objects; the object cannot be replaced this way.", "Open Logs and report the object named in the message."],
        action: Some(("Open Extras", "extras:objects")) },
    // Objects that keep the game's own animation or collision (deadlock-components keep_blocks.rs).
    Rule { any: &["the game's own animation or collision cannot be kept in the rebuilt ability object"], all: &[],
        cause: "This ability object keeps the game's own animation or collision unchanged, and the compiled model did not fit them (its skeleton, its blocks or its references came out otherwise), so the build stopped before packaging it.",
        steps: &["Open Logs and copy the build's last lines.", "Report them with the object and the file you used; until then, remove the row in Extras → Objects to build the rest of your mod."],
        action: Some(("Open Logs", "logs")) },
    // Objects whose cloth is kept as the game's own: the object is decompiled a second time
    // without its cloth for the bones' resting places (deadlock-pipeline object_cloth.rs).
    // Before the general decompile rule, whose word "decompil" the second message contains.
    Rule { any: &["did not write the game's ability object without its cloth"], all: &[],
        cause: "This ability object has cloth, so the app decompiles the game's object a second time without its cloth to read where its bones rest, and Source 2 Viewer wrote nothing that time, usually because the Source 2 Viewer CLI is older than the app needs.",
        steps: &["Download the latest Source 2 Viewer CLI (Settings → Get programs) and replace the old Source2Viewer-CLI.exe.", "Build again.", "If it still fails, open Logs and report the build's last lines with the object; until then, remove the row in Extras → Objects to build the rest of your mod."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["decompiles with other bones without its cloth"], all: &[],
        cause: "This ability object has cloth, and the game's object decompiled with its cloth and without it names different bones, so the app cannot take the bones' resting places from the one without the cloth and stopped before compiling.",
        steps: &["Open Logs and copy the build's last lines.", "Report them with the object; until then, remove the row in Extras → Objects to build the rest of your mod.", "A newer Source 2 Viewer CLI (Settings → Get programs) may decompile it otherwise: replace it and build again."],
        action: Some(("Open Logs", "logs")) },
    // Objects with cloth: game data the decompile leaves out is put back from the game's own
    // key values (deadlock-pipeline object_cloth.rs `with_dropped_game_data`).
    Rule { any: &["in a form the app does not know", "decompiles without exactly one game data list", "game data list has no entries"], all: &["ability object"],
        cause: "This ability object has cloth, and the app puts back game data that Source 2 Viewer leaves out of the decompiled object (such as the cloth's ground plane). The game's object or its decompile held that game data in a form the app does not know, so the build stopped before compiling.",
        steps: &["Open Logs and copy the build's last lines.", "Report them with the object; until then, remove the row in Extras → Objects to build the rest of your mod.", "A newer Source 2 Viewer CLI (Settings → Get programs) may decompile it otherwise: replace it and build again."],
        action: Some(("Open Logs", "logs")) },
    // Objects with parts kept as the game's own in every level of detail: the decompiled model is
    // changed to bind and order the bones as the game's file does (deadlock-pipeline object_levels.rs).
    // Before the general decompile rule, whose word "decompil" some of these messages contain.
    Rule { any: &["the game's kept parts state no bones they are bound to", "states no do_not_discard", "the game's kept parts are bound to is not in the decompiled model", "the bones of the game's object could not be put in the game's order", "the game's object holds no single attachment list", "the decompiled model has no format line"], all: &[],
        cause: "This ability object keeps some of its parts as the game's own in every level of detail, so the app marks and orders its bones and moves its attachments as the game's file has them before compiling. The decompiled object did not hold what that needs, so the build stopped before compiling.",
        steps: &["Open Logs and copy the build's last lines.", "Report them with the object; until then, remove the row in Extras → Objects to build the rest of your mod.", "A newer Source 2 Viewer CLI (Settings → Get programs) may decompile it otherwise: replace it and build again."],
        action: Some(("Open Logs", "logs")) },
    Rule { any: &["the ability object's kept animation or collision is no longer the game's own"], all: &[],
        cause: "The built ability object no longer holds the game's own animation or collision exactly (the game's object changed, or the built file was changed after the build).",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    // Objects whose model data is written back from the game's own file (deadlock-components write_back.rs),
    // and objects with parts kept as the game's own.
    Rule { any: &["the game's own model data cannot be written into the rebuilt ability object"], all: &[],
        cause: "This ability object takes a few details of its model data from the game's own file, and the compiled model differed from the game's in more than those details, so the build stopped before packaging it.",
        steps: &["Open Logs and copy the build's last lines.", "Report them with the object and the file you used; until then, remove the row in Extras → Objects to build the rest of your mod."],
        action: Some(("Open Logs", "logs")) },
    Rule { any: &["the ability object's model data written from the game's own file is no longer the game's", "the ability object's parts kept as the game's own no longer match the game's object"], all: &[],
        cause: "The built ability object no longer matches the game's own object where it takes its data or parts from it (the game's object changed, or the built file was changed after the build).",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["the compiled ability object differs from the game's", "does not use exactly its own materials", "the compiler wrote a file the ability object build did not expect"], all: &[],
        cause: "The compiled ability object kept more than its new mesh different from the game's (bones, attachments, physics, references or materials), so the build stopped before packaging it.",
        steps: &["Open Logs and copy the build's last lines.", "Report them with the object and the file you used; the build packages nothing for this object until it compiles the same as the game's."],
        action: Some(("Open Logs", "logs")) },
    // Clips taken from another hero (Motion; deadlock-project taken_clip.rs,
    // deadlock-components hero_clips.rs, taken_clips.rs).
    // One rule for each reason, so the help says the one that applies; the last
    // is for a reason without a sentence of its own.
    Rule { any: &["only animations can be taken from another hero", "either made from your animation or taken from another hero", "a clip taken from another hero has no file of its own",
                  "choose the other hero (its model, .vmdl) and one of its clips", "the part of the other hero's clip that plays must start",
                  "choose the other hero and the clip this clip is taken from", "choose one of this hero's clips to take from another hero"], all: &[],
        // First of the taken rules: the card's own check titles this "This clip cannot be taken
        // from another hero", which the rules below match. The message does not name the clip,
        // so the steps name both places a clip is changed on; the Motion page links on to the
        // Select screen page.
        cause: "A clip taken from a game animation is saved with a choice the app does not accept: on another kind of row, beside a clip made from your animation or a file of its own, or with a hero, clip or start out of range.",
        steps: &["Select the clip where it is listed: an animation of a menu screen on the Select screen page under Menu animations, every other clip on the Motion page.",
                 "Under Your replacement, choose A game animation and pick the hero (Another hero, or the hero's own animations) and the animation again, choose one of the other ways, or click Remove.",
                 "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the game adds it on top of other clips"], all: &["this clip cannot be taken from another hero"],
        cause: "The game does not play this clip as a full pose of the body: it adds it on top of other clips (a lean or a layer). Only full poses can be taken from another hero.",
        steps: TAKEN_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["it holds a single pose, not a motion"], all: &["this clip cannot be taken from another hero"],
        cause: "The game holds this clip as one still pose, and it is not one of the held menu poses, which are the only poses that can be taken from another hero.",
        steps: TAKEN_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["measured from the model instead of from their parent bone"], all: &["this clip cannot be taken from another hero"],
        cause: "The game stores some bones of this clip by where they are in the whole model, not by how they turn on the bone above them. The app does not write clips of that kind.",
        steps: TAKEN_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["some of its bones change size"], all: &["this clip cannot be taken from another hero"],
        cause: "Some bones of this clip grow or shrink while it plays, or a bone of the body has a size of its own in it (or hangs below a bone that has one). The app does not write clips of that kind; a prop bone with a size that stays the same is carried as the game has it.",
        steps: TAKEN_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["this clip cannot be taken from another hero"], all: &[],
        cause: "The game stores this clip in a way the app does not write, so it cannot be taken from another hero.",
        steps: TAKEN_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["that clip of the other hero cannot be used"], all: &[],
        cause: "The other hero's clip is not a full pose of the body (the game adds it on top of other clips, or samples bones in the model's space), so it cannot be carried onto this hero.",
        steps: &["On the Motion page, choose another of that hero's clips for this clip: the list marks the ones that can be used."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the hero this clip is taken from is not in the game", "the other hero's clip this clip is taken from is not in the game"], all: &[],
        cause: "The clip is taken from a hero or a clip this game does not have (a game update may have renamed or removed it).",
        steps: &[FIND_CLIP, "Under How the replacement is made, choose another hero and one of its clips, or another way to replace the clip.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["own animations cannot be carried onto its clips"], all: &[],
        cause: "The hero's own skeleton lacks body bones a clip is carried on (the message names them), so none of its own animations can be taken for its clips. Some heroes are built differently, for example a body without the usual spine.",
        steps: &["On the Motion page, take the clip from another hero (the hero list marks the heroes whose body cannot be carried over), or replace it with a compiled clip file."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["do not share the body a clip is carried on"], all: &[],
        cause: "The two heroes' skeletons do not share the body bones a clip is carried on (the message names what is missing or hangs differently). Some heroes are built differently, for example a rider on a mount or a body without the usual spine.",
        steps: &["On the Motion page, take the clip from another hero: the hero list marks the heroes whose body cannot be carried over."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the other hero's clip could not be read"], all: &[],
        cause: "The app could not decode the other hero's compiled clip, so nothing can be taken from it.",
        steps: &["On the Motion page, choose another of that hero's clips, or another hero.", "If it happens with every clip after a game update, open Logs, copy the last lines and report them."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the part of the other hero's clip that plays does not fit"], all: &[],
        cause: "At its own speed, the part of the other hero's clip that plays starts too late: from that start the other clip ends before this hero's clip does (the game fixes this clip's length).",
        steps: &["On the Motion page, move the start of the part earlier, or let the whole clip play faster or slower to fit (stretched).", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the other hero's clip or a hero's skeleton changed in the game since this build", "a clip taken from another hero changed since this build"], all: &[],
        cause: "A clip taken from another hero no longer matches this mod: the choice changed on the Motion page, or a game update changed the other hero's clip or a skeleton since the build.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    // The ways a taken animation plays on a menu screen (loop, once, hold one
    // moment; deadlock-project taken_clip.rs, deadlock-components hero_clips.rs).
    // The turn of a taken pose towards the camera (deadlock-project taken_clip.rs
    // TakenTurn, deadlock-components hero_clips.rs).
    Rule { any: &["cannot yet turn a taken animation towards the camera"], all: &[],
        cause: "The clip is saved with the choice to turn the taken animation towards the camera of the hero selection screen, which this version of the app does not build yet.",
        steps: &[FIND_CLIP, "Under Turn, choose As the animation is made.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the camera of the hero selection screen could not be read"], all: &[],
        cause: "One of the game's files is missing, or another program has it open. Both happen while Steam updates the game.",
        steps: &["Wait until Steam has finished updating the game.", "If it still happens, let Steam verify the game files."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["is turned towards the camera only while the hero is hovered"], all: &[],
        cause: "Only the hero selection screen, while the hero is hovered, has a camera the app can read, so only an animation the game plays there can be turned towards it. This clip plays elsewhere.",
        steps: &[FIND_CLIP, "Under Turn, choose As the animation is made.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["is turned towards the camera only when it plays once, plays in a loop or holds one moment"], all: &[],
        cause: "A turn towards the camera is saved for a taken animation that does not play once, play in a loop or hold one moment on a menu screen, for example after the way it plays was changed in the project file.",
        steps: &[FIND_CLIP, "Choose how the taken animation plays again, or choose As the animation is made under Turn.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["cannot yet play a taken animation in a loop, once, or held at one moment"], all: &[],
        cause: "The clip is saved with a way to play the taken animation (in a loop, once, or held at one moment) that this version of the app does not build yet.",
        steps: &[FIND_CLIP, "Remove the choice of how the taken animation plays, so the clip keeps the game's length.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["only where the game shows the hero on the hero selection screen or in the shop during a match"], all: &[],
        cause: "Only the hero selection screen and the shop during a match wait for their animation, so only a clip the game plays there can take the length of the taken animation. This clip plays elsewhere: during a match the game moves on when the clip ends, and elsewhere nothing of it is seen.",
        steps: &[FIND_CLIP, "Remove the choice of how the taken animation plays: the clip then fits the game's length.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["so a taken animation cannot loop there"], all: &[],
        cause: "The hero selection screen plays its animation one time (while the hero is hovered, and at the moment the hero is picked) and keeps the last pose, so it never repeats a taken animation.",
        steps: &[FIND_CLIP, "Choose to play the taken animation once.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    // An animation that repeats while the hero is hovered (hero_clips.rs
    // TakenSwitches::hover_loop; the hero's menu graph, motion.rs looped_on_hover).
    Rule { any: &["the app cannot make a taken animation repeat"], all: &[],
        cause: "At the moment the hero is picked, the hero selection screen plays its animation one time and then the game's own animation goes on. The app can make an animation repeat only while the hero is hovered.",
        steps: &[FIND_CLIP, "Choose to play the taken animation once.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the app cannot make this animation repeat while the hero is hovered"], all: &[],
        cause: "To repeat an animation while the hero is hovered, the app changes one value in a copy of the hero's menu file from the game. In this hero's file it did not find the one place it knows how to change, for example after a game update changed the hero's menu screens.",
        steps: &[FIND_CLIP, "Choose to play the animation once.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the hero's menu file changed in the game since this build"], all: &[],
        cause: "The mod makes an animation repeat while the hero is hovered, and for that it carries a copy of the hero's menu file from the game. A game update changed that file since the build, or the copy in the build is not the one the app writes.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    // The hero's own model carried for its cloth on the menu screens (menu_cloth.rs
    // model_with_live_cloth; hero_clips.rs TakenSwitches::menu_cloth_model). A model
    // the app cannot write the setting into stops no build, so it has no rule.
    Rule { any: &["the hero's model changed in the game since this build"], all: &[],
        cause: "The mod carries a copy of the hero's own model from the game, so that the hero's cloth keeps moving on the menu screens. A game update changed that model since the build, the choice was switched on or off since then, or the copy in the build is not the one the app writes.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["so a taken animation cannot play once and stop there"], all: &[],
        cause: "The shop repeats the hero's animation for as long as it is shown, so a taken animation there cannot stop at its end.",
        steps: &[FIND_CLIP, "Choose to play the taken animation in a loop.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["holding one moment is offered only for the animation of the hero hovered"], all: &[],
        cause: "This version of the app holds one moment of a taken animation only for the hero hovered on the hero selection screen. This clip also plays at the moment the hero is picked or in the shop during a match, where holding one moment is not offered yet.",
        steps: &[FIND_CLIP, "Choose to play the taken animation once (at the moment the hero is picked) or in a loop (in the shop).", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["no way of playing a taken animation suits every place it plays"], all: &[],
        cause: "The game plays this one animation file in two places that play it differently: the shop repeats it, the hero selection screen plays it once. A taken animation written for one would look wrong in the other.",
        steps: &[FIND_CLIP, "Remove the choice of how the taken animation plays: the clip then fits the game's length.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["cannot play on it once or in a loop yet"], all: &[],
        cause: "The game keeps this menu pose as one single frame. This version of the app does not yet lengthen such a pose into a whole animation.",
        steps: &[FIND_CLIP, "Choose to hold one moment of the taken animation instead.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the moment to hold is past the end"], all: &[],
        cause: "The moment chosen to hold comes after the end of the taken animation (the message gives both times).",
        steps: &[FIND_CLIP, "Choose a moment to hold within the length of the taken animation.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["plays in a loop, once, or held at one moment from 0 to 3600 seconds"], all: &[],
        cause: "A clip taken from another hero is saved with a way to play it the app does not accept: a held moment out of range or missing, or a way beside a timing or a start of its own.",
        steps: &[FIND_CLIP, "Choose again how the taken animation plays, then save.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    // Clips made from an animation (Motion; deadlock-preparation clip_making.rs and
    // animation_export.py, deadlock-project made_clip.rs, deadlock-components
    // made_clips.rs, made_clips.rs). Before the Blender rules: some come from a Blender run.
    // How a made clip plays on a menu screen (made_clip.rs way, made_clips.rs MENU_WAYS).
    Rule { any: &["cannot yet play a clip made from an animation in a loop, once, or held at one moment"], all: &[],
        cause: "The clip is saved with a way to play your animation on a menu screen (in a loop, once, or held at one moment) that this version of the app does not build yet.",
        steps: &[FIND_CLIP, "Remove the choice of how the clip plays, so it keeps the game's length.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["this way of playing a clip made from an animation does not suit where the game plays this clip", "how a clip made from an animation plays on a menu screen does not fit its other choices"], all: &[],
        cause: "The way the clip made from your animation plays does not suit where the game plays it, or does not fit its other choices (a part from a chosen second, a loop blend, a held moment). The message says which.",
        steps: &[FIND_CLIP, "Choose again how the clip plays, as the message says.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["the moment to hold is past the end of the animation the clip is made from"], all: &[],
        cause: "The moment held is later than the end of your animation (for example after the animation was shortened in its file).",
        steps: &[FIND_CLIP, "Choose a moment within the animation's length.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    // The height of a made menu pose (made_clip.rs pose_height, made_clips.rs placement).
    Rule { any: &["cannot yet set the height of your pose on a menu screen", "the height of your pose is set only for a pose the hero holds on a menu screen"], all: &[],
        cause: "The clip is saved with a height for your pose (by the head or the feet, higher or lower), which applies only to a pose the hero holds on a menu screen and which this version of the app does not build yet.",
        steps: &[FIND_CLIP, "Remove the height choice from the clip.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["your pose can be moved at most"], all: &["higher or lower"],
        cause: "The height of your pose is moved further than the app allows, for example after the project file was edited by hand.",
        steps: &[FIND_CLIP, "Under Higher or lower, choose a value within the limit.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["clips are made from an animation with blender"], all: &[],
        cause: "Making a clip from your animation reads your animation file with Blender, and no Blender is chosen.",
        steps: &["Open Settings and choose blender.exe.", "Save, then make the clip again on the Motion page."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["a clip is made from an animation of a rigged character that the app prepared"], all: &[],
        cause: "A clip is made from an animation of your own rigged character, using what the app saved when it prepared that character for the hero. This project's model is a ready-made DMX, or was prepared as Unrigged humanoid (without a skeleton of its own), so it has nothing to animate and preparing it again would not change that.",
        steps: &["Open Prepare model and choose your rigged character file (a Blender, FBX, glTF or MMD model with its skeleton) as Rigged humanoid, then prepare it.", "Animate that character, then make the clip on the Motion page.", "Or keep this model and replace the clip with a compiled clip file instead."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["prepare the model first: a clip is made from an animation", "was prepared before clips could be made from an animation"], all: &[],
        cause: "A clip is made from an animation of your prepared character, using what the preparation saved about how it fits the hero. This project has no prepared model, or it was prepared by an earlier version of the app that did not save that.",
        steps: &["Open Prepare model and click Prepare model (your choices stay as they are).", "Open Motion and make the clip again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["skeleton differs from your prepared character", "no armature with the bones of your prepared character"], all: &[],
        cause: "The animation file's armature is not the one your model was prepared from: a bone the animation needs is missing or was moved.",
        steps: &["Animate the file you prepared the model from, or a copy of it (an FBX or glTF file exported from it works too), without changing the armature's bones.", "On the Motion page, choose that file again and make the clip."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["has fewer than two frames to sample", "is too long to sample"], all: &[],
        cause: "The chosen animation in your file cannot be sampled: it holds one frame only (a pose, not a motion), or it is longer than 20,000 frames.",
        steps: &["In Blender (or the program you exported the file from), give the animation at least two frames (a start and an end key) and at most 20,000, then save or export the file again.", "On the Motion page, choose the action again and make the clip."],
        action: Some(("Open Motion", "motion")) },
    // One rule for each reason (clip_making.rs ADDITIVE, SINGLE_POSE, MODEL_SPACE,
    // SCALED, SCALED_BONE), so the help says the one that applies.
    Rule { any: &["the game adds it on top of other clips"], all: &["this clip cannot be made from an animation"],
        cause: "The game does not play this clip as a full pose of the body: it adds it on top of other clips (a lean). The app can only make full poses from an animation.",
        steps: MADE_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["it holds a single pose, not a motion"], all: &["this clip cannot be made from an animation"],
        cause: "The game holds this clip as one still pose, and the app makes moving clips from an animation, not poses.",
        steps: MADE_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["samples some of its bones in the model's space"], all: &["this clip cannot be made from an animation"],
        cause: "The game stores some bones of this clip by where they are in the whole model, not by how they turn on the bone above them. The app does not write clips of that kind.",
        steps: MADE_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["some of its bones change size"], all: &["this clip cannot be made from an animation"],
        cause: "Some bones of this clip grow or shrink while it plays. The app does not write clips of that kind.",
        steps: MADE_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["hangs below a bone that does"], all: &["this clip cannot be made from an animation"],
        cause: "Your animation moves the bone named in the message, and in the game's clip that bone, or a bone it hangs below, has a size of its own (the game can grow or shrink it there). The app places the bones your animation moves without sizes, so it does not write this clip.",
        steps: MADE_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["this clip cannot be made from an animation"], all: &[],
        cause: "The game stores this clip in a way the app cannot write from an animation.",
        steps: MADE_TARGET_STEPS, action: Some(("Open Motion", "motion")) },
    Rule { any: &["path is too long for blender to open"], all: &["gltf"],
        cause: "Blender cannot open a path of 260 characters or more, and a glTF file (.gltf) cannot be copied to a shorter place by itself because its data and images are read from beside it.",
        steps: &["Move the .gltf file and the files beside it (.bin and images) to a folder with a shorter path, for example C:\\Anim, or export the animation as one .glb file.", "On the Motion page, choose the file again and make the clip."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["a blink needs the hero's own upper eyelid bones", "the blink must come every", "the blink must stay closed"], all: &[],
        cause: "The blink of Face in the game (Beta) turns the hero's own upper eyelid bones in the animations the app makes from your animations. This hero has none, or a blink setting is out of range.",
        steps: &["Open Prepare model → Fit & review → Face in the game.", "Turn Blink off for a hero without eyelid bones, or set how often and how long it blinks within the limits shown.", "Build again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["face in the game: the eyes move"], all: &[],
        cause: "The movement the app adds to the hero's face (Face in the game, Beta) has an amount outside its limits.",
        steps: &["Open Prepare model → Fit & review → Face in the game.", "Set how far the eyes move (2 to 25 degrees) and how far the mouth opens (1 to 20 degrees).", "Build again."],
        action: Some(("Open Prepare model", "prepare")) },
    // Settings cannot help here: no button.
    Rule { any: &["your animation file was not found"], all: &[],
        cause: "The animation file this clip is made from is not where it was: it was moved, renamed or deleted, or its drive is not connected.",
        steps: &["Put the file back where it was (the clip's card names it), or choose it again there with Change file….", "Make the clip again."],
        action: None },
    Rule { any: &["is not made from its animation yet", "changed while the clip was being made", "the file has no animation named", "the part of the animation that plays does not fit",
                  "choose the animation file and the animation the clip is made from", "choose the animation (action) the clip is made from", "the part that plays must start", "the loop blend must be"], all: &[],
        cause: "A clip made from your animation needs to be made again: its animation file, its animation or the prepared model changed since, or a choice for it is missing or out of range.",
        steps: &[FIND_CLIP, "Check the animation file, the animation and the part that plays, then make the clip again.", "Build again."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["a clip is made from an animation in a blender, fbx or gltf file", "needs a blender, fbx or gltf file", "only animations can be made from an animation"], all: &[],
        cause: "A clip is made from an animation saved in a Blender, FBX or glTF file (.blend, .fbx, .glb or .gltf); other files and other kinds of rows cannot be used for it.",
        steps: &["On the Motion page choose your .blend, .fbx, .glb or .gltf file for the clip, or use A compiled clip file for a .vnmclip_c."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["animation replacement needs a compiled .vnmclip_c"], all: &[],
        cause: "A clip file replacement takes a compiled clip (.vnmclip_c) or a .vnmclip that names an animation DMX. An animation in a Blender, FBX or glTF file is not a clip file: the app makes it into the clip instead.",
        steps: &["Open Motion, select the clip, and under How the replacement is made choose Make it from my animation, then choose your file and its animation.", "Or choose a .vnmclip_c or .vnmclip file for the clip."],
        action: Some(("Open Motion", "motion")) },
    Rule { any: &["a clip made from an animation changed since this build"], all: &[],
        cause: "A clip made from your animation changed on the Motion page after this mod was built, so the built clip no longer matches.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["face in the game changed since this build"], all: &[],
        cause: "The movement the app adds to the hero's face (Face in the game, Beta) was changed after this mod was built, so the built animations no longer match.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    // Hero colors (Extras → Colors) recolor the game's own materials.
    Rule { any: &["hero colors change the game's own model"], all: &[],
        cause: "Hero colors recolor the game's own model, so they cannot be combined with a replacement model.",
        steps: &["Open Extras → Build options and turn off Include replacement model and textures.", "To recolor your replacement model instead, use Appearance & weapons → Surface changes.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["recolor everywhere it is used"], all: &[],
        cause: "Another game model uses the same material, so recoloring it changes that model too.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Turn on Recolor everywhere it is used if that is fine, or remove it and choose another material.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["changed since you chose it"], all: &[],
        cause: "A game update changed the game's material after you chose this color. The saved color still belongs to the old one, so loading the assets again is not enough.",
        steps: &["Open Extras and click Reload assets.", "Open Colors, select the material the message names, check its color and click Keep my color. Or click Remove color and choose the color again.", "Analyze and build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["is no longer one of this hero's materials", "is not one of this hero's materials"], all: &[],
        cause: "The hero's materials in the game changed since you chose this color, usually after a game update.",
        steps: &["Open Extras and click Reload assets.", "Open Colors, check the material and its color, then build again."],
        action: Some(("Open Extras", "extras")) },
    // Extras: commands that need the character's assets loaded (catalogs.rs).
    Rule { any: &["load this character’s assets first", "load this character's assets first"], all: &[],
        cause: "This needs the hero's game assets loaded in Extras, and they are not loaded for this hero and game.",
        steps: &["Open Extras and click Reload assets.", "Then open the tab you were using again."],
        action: Some(("Open Extras", "extras")) },
    // Extras previews read the game archive as it was when the assets were loaded (catalogs.rs).
    Rule { any: &["reload character assets"], all: &[],
        cause: "The game's files changed since this hero's assets were loaded, usually because the game was updated while the app was open.",
        steps: &["Open Extras and click Reload assets.", "Then open the tab you were using again."],
        action: Some(("Open Extras", "extras")) },
    // The effect editor (catalogs.rs effect_trees / effect_preview, effect_trees.rs).
    Rule { any: &["the effect list is not loaded", "is not one of this hero's effects", "the game files changed since the effects were loaded"], all: &[],
        cause: "The effect list shown is not the one loaded for this hero, or the game was updated since it was loaded.",
        steps: &["Open Extras and click Reload assets.", "Open Effects again and choose the effect."],
        action: Some(("Open Extras", "extras")) },
    // Hero color ranges recolor the base-color texture.
    Rule { any: &["select none of its base color"], all: &[],
        cause: "The material's color ranges match none of its base-color pixels, so they would change nothing.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Turn on Show selection and click Pick color on the preview to center a range on the part you want, or widen the hue, saturation or brightness range.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["color ranges cannot change", "color ranges need a bc7"], all: &[],
        cause: "This material's base-color texture is stored in a form that color ranges cannot rewrite.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Remove its color ranges and use Tint, Saturation and Brightness instead.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    // Color ranges that give a new color or change one part (`color_ranges` switches, `color_parts`).
    Rule { any: &["cannot give a color range a new color of its own yet", "cannot recolor one part only yet"], all: &[],
        cause: "This color range uses something this version of the app keeps switched off until it has been checked in the game.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Remove that color range, or set it to Everywhere this color when it changes one part only.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["is no longer on a part of the model"], all: &[],
        cause: "The spot a one-part color range was picked on is not on any part of the model any more, usually because a game update changed the model.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Pick the part again on the character, or set the range to Everywhere this color.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the parts of the model could not be read"], all: &[],
        cause: "The build could not read the model's parts that a color range for one part needs.",
        steps: &["For the game's own hero: open Extras, click Reload assets and wait for the hero's model to appear on the Colors page.", "For your own model: prepare it again on Prepare model.", "Or set the range to Everywhere this color, then build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["so a color range cannot change one part of it"], all: &[],
        cause: "The material has one plain base color and no image, so there is no part of it to recolor on its own.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Set the range to Everywhere this color, or use Tint.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the hero's model changed since this mod was built"], all: &[],
        cause: "The game's hero model changed since the mod was built (a game update), and a color range changes one part of it.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["new color needs both its hue and its saturation"], all: &[],
        cause: "A saved color range holds only half of a new color, so it cannot be built.",
        steps: &["Open Extras → Colors and select the material.", "Remove that color range and pick its color again.", "Save the project."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["the game texture of", "no longer names the base-color texture"], all: &[],
        cause: "The game's base-color texture of this material changed since the mod was built, usually after a game update.",
        steps: &["Open Build & install and build again.", "Install the new build."],
        action: Some(("Open Build & install", "build")) },
    Rule { any: &["hero colors support pbr.vfx materials only", "has no tint setting", "has no saturation or brightness setting", "changes nothing. set a tint", "could not be read as a compiled material"], all: &[],
        cause: "This hero material does not have the color setting you changed.",
        steps: &["Open Extras → Colors and select the material named in the message.", "Use the controls it offers, or remove it and choose another material.", "Build again."],
        action: Some(("Open Extras", "extras")) },
    Rule { any: &["particlefloattype_t", "schema mismatch"], all: &[],
        cause: "The character model was compiled with a compiler that cannot build hero models, such as Reduced CSDK 12's. Hero models need Reduced CSDK 13.",
        steps: MODEL_TOOLSET_STEPS, action: Some(("Open Settings", "settings")) },
    Rule { any: &["model compiler is not set up", "model compiler is missing", "model game configuration is missing", "model compiler executable must be"], all: &[],
        cause: "No model compiler is selected (Reduced CSDK 13 as the Community SDK compiles the hero model), or the selected one is incomplete.",
        steps: MODEL_TOOLSET_STEPS, action: Some(("Open Settings", "settings")) },
    // A hero model decompiled into a source revision this version of the app does
    // not know (modeldoc.rs source_format): a newer Source 2 Viewer CLI than the
    // app was made for.
    Rule { any: &["source format/guid; refusing an unreviewed conversion", "unsupported modeldoc source version"], all: &[],
        cause: "Your Source 2 Viewer CLI is newer than this version of the app knows: it extracted the hero's model in a newer source format, which the app does not read yet.",
        steps: &["Update Deadlock Mod Builder to its latest version (About this build, at the bottom left, shows the version you have), then build again.", "Or use the previous Source 2 Viewer CLI: download the earlier release (Settings → Get programs opens the list of releases), replace Source2Viewer-CLI.exe with it or choose it in Settings → Source 2 Viewer CLI, and click Save settings.", "Build again. The app extracts the hero's files again with the Source 2 Viewer CLI you chose."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["no valid format conversion"], all: &["modeldoc"],
        cause: "The selected model compiler is not the version the app needs (it cannot read ModelDoc 41).",
        steps: &["Open Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler….", "Download the pinned toolset, or click Verify existing acquisition for the one you have.", "Click Test original hero compatibility, then Use this toolset in settings.", "Build again."],
        action: Some(("Set up model compiler", "setup")) },
    // DepotDownloader asked for a password nobody can type: tool runs have no
    // console and no input. It then crashes in SteamKit's LogOn.
    Rule { any: &["enter account password", "logon requires a username and password or access token", "did you forget to specify -remember-password"], all: &[],
        cause: "DepotDownloader has no saved Steam sign-in for this account. The app runs it in the background without a console window, so it cannot ask for your password.",
        steps: &["On Model tool setup, click Sign in to Steam… under Steam username.", "Type your Steam password and Steam Guard code in the DepotDownloader window that opens. The app never sees them; DepotDownloader saves the sign-in and the window closes by itself.", "Click Fetch manifests and plan again.", "Or choose Steam mobile QR sign-in and scan the code that appears on screen with the Steam app."],
        action: Some(("Open Model tool setup", "setup")) },
    Rule { any: &["sign-in window closed before the sign-in was saved"], all: &[],
        cause: "DepotDownloader's sign-in window closed before Steam accepted the sign-in (for example after a wrong password or Steam Guard code).",
        steps: &["Click Sign in to Steam… again.", "In the window that opens, type the password of the Steam account named in Steam username, then the Steam Guard code from your phone or email.", "Wait until the window closes by itself; the app then says Signed in."],
        action: Some(("Open Model tool setup", "setup")) },
    Rule { any: &["access token was rejected"], all: &[],
        cause: "The Steam sign-in DepotDownloader saved has expired or was signed out.",
        steps: &["On Model tool setup, click Sign in to Steam… and sign in again.", "Click Fetch manifests and plan again."],
        action: Some(("Open Model tool setup", "setup")) },
    // The QR code was not scanned before Steam gave up (or the sign-in was refused).
    Rule { any: &["failed to authenticate with steam", "initializesteam failed"], all: &[],
        cause: "Steam sign-in did not finish: the QR code was not scanned in time, or Steam refused the sign-in.",
        steps: &["Click Fetch manifests and plan again. When the Steam QR code appears on screen, scan it with the Steam app on your phone (Steam Guard → scan a QR code). It renews every few seconds; scan the one shown.", "Your account needs Counter-Strike 2 in its library (it is free); installing it is not needed.", "If Steam reports too many attempts, wait 30 minutes and try again.", "Or choose a locally authenticated Steam account and click Sign in to Steam…."],
        action: Some(("Open Model tool setup", "setup")) },
    Rule { any: &["logon", "login", "password", "steam guard", "rate limit", "ratelimit", "access token"], all: &["steam"],
        cause: "Steam sign-in did not finish inside DepotDownloader.",
        steps: &["Use Steam mobile QR sign-in and scan the code that appears on screen with the Steam app on your phone.", "With a Steam username, click Sign in to Steam… first so DepotDownloader can save the sign-in.", "Your account needs Counter-Strike 2 in its library (it is free); installing it is not needed.", "If Steam reports too many attempts, wait 30 minutes and try again."],
        action: Some(("Open Logs", "logs")) },
    Rule { any: &["choose depotdownloader.exe", "depotdownloader.exe was not found", "is the downloaded zip. extract it first (right-click → extract all), then select the depotdownloader.exe", "select the depotdownloader.exe inside the extracted"], all: &[],
        cause: "The app could not find DepotDownloader.exe at the path you gave.",
        steps: &["Download DepotDownloader-windows-x64.zip with the link on the Set up model compiler… page.", "Right-click the ZIP → Extract All.", r"In DepotDownloader executable, select the DepotDownloader.exe inside the extracted folder, for example C:\Tools\DepotDownloader\DepotDownloader.exe.", "Click Fetch manifests and plan again."],
        action: Some(("Open Model tool setup", "setup")) },
    Rule { any: &["depotdownloader"], all: &["failed"],
        cause: "DepotDownloader stopped with an error while talking to Steam or downloading.",
        steps: &["Open Logs and read DepotDownloader's last lines; they say whether sign-in, the licence or the network failed.", "Use Steam mobile QR sign-in and scan the code that appears on screen; the account needs Counter-Strike 2 in its library (free).", "Check your internet connection and free disk space, then click Fetch manifests and plan again. A download continues where it stopped."],
        action: Some(("Open Logs", "logs")) },
    Rule { any: &["nothing has been downloaded into"], all: &[],
        cause: "Verify only checks a finished download, and this folder has none yet.",
        steps: &["Click Fetch manifests and plan and approve the Steam sign-in.", "Review the plan, then click Download.", "Verify runs by itself after the download."],
        action: Some(("Open Model tool setup", "setup")) },
    Rule { any: &["community sdk is incomplete", "folder around the sdk", "sdk game configuration is missing", "choose the community sdk folder"], all: &[],
        cause: "Settings → Community SDK does not point at a complete Community SDK folder (Reduced CSDK 13, or the older Reduced CSDK 12).",
        steps: &[r"Open the Reduced_CSDK_13 folder you extracted. The right folder directly contains the folders game and content.", r"If there is a Reduced_CSDK_13 folder inside another Reduced_CSDK_13 folder (the ZIP extracts that way), choose the inner one, or move it to C:\CSDK13.", "In Settings → Folders and tools, click Detect tools, then Check paths (in the new-user setup: Save and check tools); fix any field marked red.", "If game\\citadel\\gameinfo.gi is missing, extract the whole ZIP again into a new, empty folder."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["resource compiler is empty", "resource compiler points outside", "select the material compiler", "select resourcecompiler.exe", "the resource compiler must belong"], all: &[],
        cause: "Settings → Resource compiler is empty, or it is not the Community SDK's own material compiler.",
        steps: &[r"Set Resource compiler to <Community SDK>\game\bin\win64\resourcecompiler.exe, for example C:\CSDK13\game\bin\win64\resourcecompiler.exe (in the older Reduced CSDK 12 it is game\bin_cs2\win64). Detect tools fills it in.", "The model toolset's compiler belongs only under Settings → Advanced → Downloaded model toolset (older setups) → Model compiler executable.", "Click Check paths (in the new-user setup: Save and check tools), then try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["not enough space on the disk", "os error 112", "no space left"], all: &[],
        cause: "The drive with the workspace ran out of free space.",
        steps: &["Open Settings → Storage and click the button that clears build data (caches the next build recreates).", "Empty the Recycle Bin.", "A build needs several GB free; move the workspace to a drive with more space if needed."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["os error 32", "being used by another process", "os error 33"], all: &[],
        cause: "Another program has a file open that the app needs to change.",
        steps: &["Close Deadlock (the game locks installed VPK files).", "Close Blender and any File Explorer window showing the project or addon folder.", "If the project or SDK is inside OneDrive, pause syncing while you build.", "Try again."],
        action: None },
    Rule { any: &["access is denied", "os error 5)", "permission denied"], all: &[],
        cause: "Windows refused access to a file or folder.",
        steps: &["Close Deadlock, Blender and File Explorer windows showing the project, then try again.", r"Avoid protected folders such as C:\Program Files for the workspace, the SDK and the toolset; use for example C:\CSDK13.", "If an antivirus quarantined resourcecompiler.exe or DepotDownloader.exe, restore it and allow it."],
        action: None },
    // MMD models (.pmx, .pmd) are imported with the MMD Tools add-on in the
    // user's Blender (deadlock-preparation mmd_source.py; the tests read the
    // phrases from that file).
    Rule { any: &["mmd tools is not installed for blender"], all: &[],
        cause: "MMD models (.pmx and .pmd files) are imported with the MMD Tools add-on for Blender, and the Blender this app uses does not have it.",
        steps: &["Open the Blender set in Settings → Blender executable: the version named in the message. The add-on must be installed in that same version.", "In Blender, open Edit → Preferences → Get Extensions. If Blender asks, allow online access.", "Search for MMD Tools and click Install, then close Blender. The MMD Tools page explains the installation: https://extensions.blender.org/add-ons/mmd-tools/ (Settings → Blender executable has the link).", "Prepare the model again.", "Or import the model in Blender with MMD Tools yourself, save it as a .blend file and choose that file instead."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["could not be turned on"], all: &["mmd tools is installed for blender"],
        cause: "MMD Tools is installed in the Blender this app uses, but it failed to load.",
        steps: &["In Blender, open Edit → Preferences → Get Extensions and update MMD Tools, or remove it and install it again.", "Check that the MMD Tools version supports this Blender version (its page lists the Blender versions).", "Close Blender and prepare the model again.", "Or import the model in Blender with MMD Tools yourself, save it as a .blend file and choose that file instead."],
        action: Some(("Open Logs", "logs")) },
    Rule { any: &["mmd tools could not read"], all: &[],
        cause: "MMD Tools could not read the model file: it is damaged, cut off, or in a form the add-on does not support.",
        steps: &["Download or extract the model again; a cut-off download often causes this.", "Check that the file opens in MikuMikuDance or PMX Editor.", "Or import it in Blender with MMD Tools yourself, save it as a .blend file and choose that file instead."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["too long for blender: its path is"], all: &[],
        cause: "Your model file, or the Blender copy the app makes of it in the workspace, has a path too long for Blender.",
        steps: &[r"If the message names your model file, move its folder to a shorter path such as C:\Models and choose the model again.", r"If it names the copy, open Settings and choose a shorter Workspace folder, for example C:\DMB.", "Prepare the model again."],
        action: Some(("Open Settings", "settings")) },
    // FBX staging searches the model's folder for its textures (issue #7).
    Rule { any: &["fbx texture folder too large", "too many files to search for its textures"], all: &[],
        cause: "Your model's folder holds too many files for the app to search it for the model's textures, for example when the model sits in Downloads.",
        steps: &["Make a new folder for the model alone and move (or export) the model file and its textures into it, keeping any texture subfolders.", "In Character & model, choose the model file in its new folder.", "Prepare the model again."],
        action: Some(("Open Character & model", "project")) },
    // Issue #7: Blender cannot open a staged file from 260 characters on.
    // Textures get a shorter copy by themselves (source.rs shorter_copies);
    // these messages remain for the model file, a glTF data file, and a
    // workspace too long for even a short name.
    Rule { any: &["too long for blender"], all: &[],
        cause: "A file of your model gets a path too long for Blender once the app copies it into the workspace, and the app cannot shorten that path by itself.",
        steps: &["If the message names your model file, give it a shorter name and choose it again in Character & model. If it names a glTF data file (.bin), export the model again with shorter folder and file names.", r"Or open Settings and choose a shorter Workspace folder, for example C:\DMB. This is the only way when the message says even a short name is too long.", "Prepare the model again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["os error 206", "filename or extension is too long", "path is too long", "too long for the compiler"], all: &[],
        cause: "A file path is longer than Windows allows.",
        steps: &[r"If the message names a file of your model, give it a shorter name, or choose a shorter Workspace folder in Settings, for example C:\DMB.", r"If it names the model compiler or the SDK, move the Community SDK folder to a short path such as C:\CSDK13 and update Settings → Community SDK and Resource compiler.", "On Prepare model, click Prepare model again so material names are shortened.", "Try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["incorrect function. (os error 1)"], all: &[],
        cause: "A path points at a drive or a location Windows cannot use as a normal folder.",
        steps: &[r"Choose a real folder, not a drive letter on its own (C:\ or D:\).", "Network drives, cloud placeholders and virtual drives can fail; use a folder on a local disk.", "Click Check paths in Settings."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["os error 2)", "os error 3)", "cannot find the file specified", "cannot find the path specified"], all: &[],
        cause: "A file or folder the app expected is not there anymore (moved, renamed or deleted).",
        steps: &["Click Check paths in Settings and fix any field marked red.", "If your model file moved, choose it again in Character & model.", "Reopen the project if its folder moved."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["blender is not configured", "blender executable not found"], all: &[],
        cause: "Blender is needed to prepare Blender, FBX, glTF and MMD models, and the app cannot find it.",
        steps: &["Install Blender 5.2 LTS (Settings → Get programs has the link).", r"In Settings → Folders and tools → Blender executable, select blender.exe, for example C:\Program Files\Blender Foundation\Blender 5.2\blender.exe.", "Click Save settings and prepare again."],
        action: Some(("Open Settings", "settings")) },
    // Blender's own import messages for a model file it cannot read (the ability
    // object's file has its own rule above). Before the general Blender rule: the
    // cause is the file, not Blender.
    Rule { any: &["ascii fbx files are not supported"], all: &[],
        cause: "Blender cannot read this FBX file. It is an ASCII (text) FBX, or not an FBX file at all; Blender reads only binary FBX files.",
        steps: &["Export the file again as a binary FBX (in most programs the FBX export has a Binary or ASCII choice), or export it as glTF (.glb), or save it as a .blend.", "Choose the new file where you chose this one (Character & model for your model, the Gun tab of Prepare model for a gun file, Motion for an animation) and try again."],
        action: None },
    Rule { any: &["file format is not supported", "failed to read blend file", "not a blend file", "couldn't open file", "bad gltf:", "bad glb:", "unsupported or invalid glb"], all: &[],
        cause: "Blender cannot read the file you chose: it is damaged or incomplete (a download or copy that did not finish), or it is not really the kind of file its name says.",
        steps: &["Export or download the file again, as a .blend, a binary FBX or a glTF (.glb), and check that it opens in Blender on its own.", "Choose the new file where you chose this one (Character & model for your model, the Gun tab of Prepare model for a gun file, Motion for an animation) and try again."],
        action: None },
    Rule { any: &["export_scene_ot_gltf"], all: &[],
        cause: "Blender failed while exporting the model for the preview.",
        steps: &["Open Logs and look for the Python error under EXPORT_SCENE_OT_gltf.", "Use Blender 5.2 LTS (Settings → Blender executable, then Tool diagnostics → Validate Blender).", "In Blender, apply or remove broken modifiers and save the file, then try again."],
        action: Some(("Open Logs", "logs")) },
    // The worker's refusals of the added garment (blender.rs REFUSED). Before the general rules of Blender.
    Rule { any: &["clothing has unweighted vertices", "clothing references an armature outside", "clothing weights reference bones outside", "clothing uses a different rest skeleton", "clothing rest transform differs", "weighted clothing needs a source character armature", "the character is unrigged but clothing has an armature", "character and clothing together exceed", "the fitted clothing blender file must contain one scene"], all: &[],
        cause: "The added garment cannot be joined to your model as it is; the message says what does not fit. A garment for a model with a skeleton must be weighted to that skeleton, in the same rest pose; one for a model without a skeleton must have none.",
        steps: &["In Blender, correct the garment as the message says and save or export it under the same name.", "If the file has another name now, open Physics & preview → Tested cloth setup → Additional garment and choose it there. To go on without the garment, turn off Include an added garment.", CHECK_AND_PREPARE],
        action: Some(("Open Physics & preview", "physics:cloth")) },
    // Any other sentence that the app's Blender scripts wrote for the user.
    Rule { any: &["the app's blender script refused this"], all: &[],
        cause: "Something in your file, or in a choice on Prepare model, cannot be used as it is; the message says what it is. Blender itself works.",
        steps: &["If the message is about the file, correct it in Blender and save or export it again. If it is about a choice, change it on Prepare model.", CHECK_AND_PREPARE],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["blender"], all: &["exit code"],
        cause: "Blender stopped while preparing your model.",
        steps: &["Open Logs and look for the lines starting with Traceback or Error just before the failure.", "Check that the file opens in Blender on its own.", "Use a supported Blender: 4.2–4.5, 5.0, 5.2 LTS or 5.3 (5.2 LTS is recommended). Set it in Settings → Blender executable and click Validate Blender.", "Save the file as a new .blend without add-on data and prepare again."],
        action: Some(("Open Logs", "logs")) },
    // Automatic motion's own look at the chosen moving parts (deadlock-cloth-authoring
    // secondary.rs: NO_PARTS_CHOSEN, part_chosen_twice, no_bones_for, not_on_the_body,
    // holds_a_body_bone, no_mesh_on; its tests pin the wordings). Before the rule on a
    // model without any kept bones: "has no moving-part bones for" names chosen parts.
    Rule { any: &["no group is ticked under detected groups"], all: &[],
        cause: "Automatic secondary motion moves the hair, cloth and tail groups ticked on Prepare model, and none is ticked.",
        steps: &["Open Prepare model → Moving parts and tick the groups that should move under Detected groups (Keep all detected groups ticks every one).", "Click Prepare model again.", "Click Analyze project on Build & install, then build.",
            "For a mod without added motion, choose Preserve original physics on Physics & preview instead: it keeps only the hero's own hair and cloth."],
        action: Some(("Open Prepare model", "prepare")) },
    // secondary.rs only_held_breasts: every kept part is a chest part held still by Breast motion being off.
    Rule { any: &["breast motion is off for this project"], all: &[],
        cause: "While Breast motion is off a chest part stays still, and every moving part this project keeps is a chest part, so automatic secondary motion has nothing left to move.",
        steps: &["To let the chest parts move: open Prepare model → Moving parts, turn on Breast motion, click Prepare model again, then click Analyze project on Build & install.",
            "For a mod without added motion, choose Preserve original physics on Physics & preview instead: it keeps only the hero's own hair and cloth."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["list of moving parts twice"], all: &[],
        cause: "The project names one moving part twice, which the app itself never writes (for example after the project file was edited by hand).",
        steps: &["Open Prepare model → Moving parts, untick the group the message names and tick it again.", "Click Prepare model again, then click Analyze project on Build & install.", "If the message comes back, send the Copy for support text and the saved log (Logs → Save complete log…)."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["has no moving-part bones for"], all: &[],
        cause: "Automatic secondary motion was asked to move parts that the prepared model has no bones for. Usually the moving parts or breast motion were changed after the model was prepared. The message names the parts.",
        steps: &["Open Prepare model and click Prepare model again. Your choices are kept.", "If Keep existing physics bones (rig only) is off on the Moving parts tab, turn it on first.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["not hang from one of the hero's bones", "one of the hero's own bones"], all: &["moving part"],
        cause: "A moving part chosen for automatic motion does not fit the prepared model: it must start at one of the hero's bones and hold only bones kept from your model. The message names each such part and the bone.",
        steps: &["Open Prepare model and click Prepare model again, then click Analyze project on Build & install.",
            "If the message comes back, untick the named groups on the Moving parts tab and prepare the model once more. Those parts then follow the body and stay still; every other part keeps moving."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["no mesh is skinned to"], all: &["moving part"],
        cause: "A moving part chosen for automatic motion has bones but no mesh that follows them, so there is nothing to move. The message names each such part.",
        steps: &["Open Prepare model → Moving parts and untick the groups the message names, then click Prepare model again and click Analyze project again.",
            "If the part should move: in the program your model was made in, weight its mesh to those bones, then choose the file again and prepare it again."],
        action: Some(("Open Prepare model", "prepare")) },
    // Automatic motion without kept rig bones (issue #5: the old message here
    // never matched this rule, so it came with no help).
    Rule { any: &["prepared secondary group is missing", "has no moving-part bones", "keep existing physics bones is off"], all: &[],
        cause: "Automatic secondary motion moves the bones your model's rig already has for hair, cloth and tails, and the model in use has none of them kept.",
        steps: &["Open Prepare model → Moving parts and turn on Keep existing physics bones (rig only).", "Click Prepare model again.", "Click Analyze project on Build & install, then build.", "If no moving parts are listed there, your model's clothes have no bones of their own and cannot move; Preserve original physics keeps only the hero's own hair and cloth."],
        action: Some(("Open Prepare model", "prepare")) },
    // A joint of a moving part that sits on its parent with other joints below it
    // (deadlock-cloth-authoring secondary::joints_without_length; the message names
    // every such bone with its parent and its part). Analyze carries a bone like
    // that by the joint above it (`reviewed_groups_leaving`, with a note), at the end
    // of a chain and inside it, so this refusal is a backstop: groups handed to
    // `generate` directly, or a bone whose place cannot be measured.
    Rule { any: &["has a joint without length", "are joints without length"], all: &[],
        cause: "A moving part kept from your model's rig has a bone, inside one of its chains, that sits exactly on the bone above it. A joint needs some length to swing on, so that part cannot be made to move as it is. The message names every such bone, the bone it sits on and its moving part.",
        steps: &["Open Physics & preview → Moving parts, click Bones under the moving part the message names and untick the bone it names. That bone then moves with the bone above it and the rest of the part keeps moving. Click Analyze project again; there is no need to prepare the model again.",
            "Or open Prepare model → Moving parts and untick each group the message names, then click Prepare model again and click Analyze project again. Those parts then follow the body and stay still; every other part keeps moving.",
            "To keep every bone moving instead: in the program your model was made in, move each named bone away from its parent, or remove it and give its weights to its parent. Then choose the file again and prepare it again."],
        action: Some(("Open Physics & preview", "physics")) },
    // The compiled model's per-mesh bone list does not fit its skeleton (issue #6;
    // the message names the mesh and the value).
    Rule { any: &["invalid compiled mesh remapping table"], all: &[],
        cause: "The model compiler wrote a mesh whose bone list does not fit the compiled skeleton, so the build cannot check how that mesh moves. The message names the mesh.",
        steps: &["Open Build & install → Analysis details and fix any note about meshes without skin weights or meshes no render node uses (step 4, Mesh mapping).", "Open Prepare model and click Prepare model again, then click Analyze project on Build & install and build.", "If it still happens, send the Copy for support text and the saved log (Logs → Save complete log…)."],
        action: Some(("Open Build & install", "build")) },
    // The hero's own pieces kept beside the replacement (deadlock-pipeline built_in.rs):
    // the compiled model must draw exactly the hero's faces of them.
    // After compiling (model_compile.rs): only a build gets here.
    Rule { any: &["the compiled model is missing the hero's own pieces kept beside your meshes", "the compiled model draws the hero's own kept pieces differently"], all: &[],
        cause: "Your mod keeps some of the hero's own pieces (a weapon built into its body mesh) beside your meshes. The model compiler did not write them exactly as the hero's model has them, so the build stopped instead of making a mod with a broken weapon. The message names the piece.",
        steps: KEPT_PIECE_STEPS,
        action: Some(("Open Mesh mapping", "mapping")) },
    // While the pieces are cut from the hero's model (`plan`, `add_to_model`):
    // any step that reads the project can get here, so the help names no step.
    Rule { any: &["kept pieces:", "so its own pieces cannot be kept beside"], all: &[],
        cause: "Your mod keeps some of the hero's own pieces (a weapon built into its body mesh) beside your meshes, and the app could not cut them out of the hero's model. It stopped here instead of making or installing a mod with a broken weapon. The message names the piece.",
        steps: KEPT_PIECE_STEPS,
        action: Some(("Open Mesh mapping", "mapping")) },
    // A face of the prepared model crosses itself (deadlock-preview triangulate.rs);
    // flat folded faces are no longer refused.
    Rule { any: &["cannot triangulate"], all: &[],
        cause: "A face of your model crosses over itself (a bow-tie shaped face), so its surface cannot be split into triangles for automatic movement.",
        steps: &["In Blender, select the character's (or gun's) meshes, enter Edit Mode, select all, and use Mesh → Clean Up → Degenerate Dissolve, then Face → Triangulate Faces for anything still twisted.", "Save the file, then open Prepare model and click Prepare model again.", "Click Analyze project on Build & install again."],
        action: Some(("Open Prepare model", "prepare")) },
    // Two kept bones the model compiler writes with one name (skirt panels
    // such as 侧裙/前裙/后裙): found at Analyze, or after compiling a model
    // prepared before the app gave such bones distinct names.
    Rule { any: &["would get the same name in the compiled model", "missing or ambiguous generated bone"], all: &[],
        cause: "Two of your model's moving-part bones get the same name when the model compiler writes them: it turns every character other than A–Z, 0–9 and _ into _, so names such as 侧裙_0_0 and 前裙_0_0 become one. The model was prepared before the app gave such bones distinct names.",
        steps: &["Open Prepare model and click Prepare model again. The app now gives these bones distinct names; your moving-part choices stay.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    // A game update changed the hero's model after preparation.
    Rule { any: &["skeleton reference belongs to different original model"], all: &[],
        cause: "The game updated this hero's model after your character was prepared, so the prepared model no longer matches the hero.",
        steps: &["Open Prepare model and click Prepare model again. Your choices are kept.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["model fitting changed", "moving-part choices changed since this model was prepared", "the gun's placement changed since this model was prepared", "the gun choices changed since this model was prepared",
        "the model file or its preparation mode changed since this model was prepared", "the model's orientation changed since this model was prepared", "the scene objects changed since this model was prepared", "the shape key handling changed since this model was prepared",
        "the face choices changed since this model was prepared", "breast or butt motion choices changed since this model was prepared", "the body roles or joint matches changed since this model was prepared",
        "the landmarks changed since this model was prepared", "the finger bend or the maximum skin influences changed since this model was prepared", "does not match the model fitting choice of this project", "moving parts or breast motion changed after this model was prepared"], all: &[],
        cause: "A choice the prepared model depends on (on Prepare model, or breast motion on Physics & preview) changed after the model was prepared, so the prepared model no longer fits what the project asks for.",
        steps: &["Open Prepare model and click Prepare model again. Your choices are kept.", "Click Analyze project on Build & install, then build."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["bone identities differ", "must retain every original bone", "missing original identities", "replacement dmx skeleton"], all: &[],
        cause: "The prepared model does not belong to the selected hero (the hero changed, or the model was prepared for another one).",
        steps: &["Check the hero in Character & model.", "Open Prepare model and click Prepare model again, so the model is prepared for this hero.", "Build again."],
        action: Some(("Open Prepare model", "prepare")) },
    Rule { any: &["compiled skeleton bind transform changed"], all: &[],
        cause: "A moving-part bone came out of the compiler in a different place than prepared.",
        steps: &["Open Prepare model, click Prepare model again, then build.", "If it happens again, turn off the moving part named in the message on Physics & preview and build."],
        action: Some(("Open Physics & preview", "physics")) },
    // A kept moving-part bone next to the hero's own restored cloth (`deadlock_skeleton::check_transfer`).
    Rule { any: &["came out of the model compiler slightly away from where it was prepared", "outside original-physics transfer budget"], all: &[],
        cause: "A moving-part bone kept next to the hero's own cloth came out of the compiler slightly away from where it was prepared, and the app could not correct it, so the hero's cloth was not put back.",
        steps: &["Open Prepare model, click Prepare model again, then build.", "If it happens again, untick the moving part that holds the bone named in the message (Physics & preview → Moving parts) and build."],
        action: Some(("Open Physics & preview", "physics")) },
    // Automatic motion's cloth points (deadlock-cloth-authoring `secondary::too_many_points`,
    // `NOTHING_SIMULATED`).
    // The cause is the message's own sentence with the numbers (see LINE_CAUSE).
    Rule { any: &["too many moving bones for the cloth"], all: &[],
        cause: "@line:your moving parts need",
        steps: &["Open Physics & preview → Moving parts.",
            "Untick the parts that matter least (short strands, small ornaments) until enough bones are left out. Each part also takes 3 points of its own, so an unticked part of one bone counts as two bones. An unticked part follows its bone without swinging.",
            "If your model has hundreds of parts of one bone (a sleeve or cloak made of loose bones), leaving them out together is quicker: on Prepare model → Moving parts, click Untick all under Families of groups, or, when the parts are not listed there, click Clear group selection and tick only the parts that should move. Then click Prepare model again.",
            "Click Analyze project on Build & install again."],
        action: Some(("Open Moving parts", "physics:parts")) },
    Rule { any: &["automatic motion has nothing to simulate"], all: &[],
        cause: "Every moving part chosen for automatic motion has the Part type Rigid, so it follows its bone, and no cloth is left to move.",
        steps: &["Open Physics & preview → Moving parts and give at least one part another Part type (or Automatic).", "Or, to keep only the hero's own hair and cloth movement, choose Preserve original physics on the Physics mode tab.", "Click Analyze project on Build & install again."],
        action: Some(("Open Physics & preview", "physics")) },
    // Replacement cloth setup with the game's own model as the tested setup (issue #4).
    Rule { any: &["is the hero's own game cloth"], all: &[],
        cause: "The tested cloth reference is the hero's own game model (or carries its cloth). Replacement cloth setup needs a hair and cloth setup compiled and tested for your replacement model; the game's own models fail its checks.",
        steps: &["Open Physics & preview and choose Preserve original physics to keep the hero's own hair and cloth.", "Or choose Automatic secondary motion to make your model's own hair and clothes move.", "Analyze project again, then build."],
        action: Some(("Open Physics & preview", "physics")) },
    // deadlock-cloth sheet_frames::AXES_TOO_PARALLEL, named by secondary::named_fabric_failure.
    Rule { any: &["fabric surface axes are too nearly parallel"], all: &[],
        cause: "A long garment part (a skirt or coat moved as one sheet of cloth) bends so sharply at one joint that the cloth’s width there runs almost along its length, so the build cannot turn the cloth with the fabric at that joint. The message names the joint and its moving part as Physics & preview → Moving parts lists them.",
        steps: &["Open Physics & preview → Moving parts and find the part the message names; the joint is in that part’s list of bones.", "Set that part’s Part type to Rigid, or untick it, then click Analyze project on Build & install and build again. If the message then names the part beside it, do the same there.", "Other moving parts keep their motion."],
        action: Some(("Open Physics & preview", "physics")) },
    Rule { any: &["cloth proxy face", "fabric fold constraint", "native secondary fitting is incomplete", "cloth validation"], all: &[],
        cause: "The motion setup for one or more moving parts could not be built.",
        steps: &["Open Physics & preview and find the parts named in the message.", "Set their part type to Rigid (or switch them off), then Analyze again.", "Build again. Other moving parts keep their motion."],
        action: Some(("Open Physics & preview", "physics")) },
    // An older Source 2 Viewer CLI that does not know an option the app passes (for
    // example --skip_softbody_reconstruction, the second decompile of an ability object
    // with cloth). 21.1 answers "Argument '--…' is not recognized." with exit code 1.
    Rule { any: &["' is not recognized.", "unrecognized command or argument", "unrecognized option"], all: &["source2viewer"],
        cause: "Your Source 2 Viewer CLI is older than this app needs: it does not know an option the app passes to it (the message names the option).",
        steps: &["Update Source 2 Viewer CLI: download the latest version (Settings → Get programs) and replace the old Source2Viewer-CLI.exe.", "If the new Source2Viewer-CLI.exe is in another folder, choose it in Settings → Source 2 Viewer CLI and click Save settings.", "Try again."],
        action: Some(("Open Settings", "settings")) },
    // Source 2 Viewer's summary when it exits with code 2; it runs in the temp
    // folder, where it leaves exceptions.txt (compiler.rs source2viewer).
    Rule { any: &["file(s) failed to process"], all: &[],
        cause: "Source 2 Viewer could not decompile one or more of the hero's game files, usually after a Deadlock update or with an older Source 2 Viewer CLI.",
        steps: &["Download the latest Source 2 Viewer CLI (Settings → Get programs) and replace the old Source2Viewer-CLI.exe.", "If it still fails, open the exceptions.txt named in the message (in your temp folder) or Logs: they name the game file that could not be read. Check for a newer version of this app.", "Analyze or build again."],
        action: Some(("Open Settings", "settings")) },
    // Before the next rule: these messages contain "decompile" too, but nothing
    // failed to read (sources.rs ensure_base, compiler.rs decompile_from_archive).
    Rule { any: &["select source2viewer cli in settings", "auto-decompile is disabled"], all: &[],
        cause: "The hero's own game files have not been extracted yet, and the app cannot extract them: Source 2 Viewer CLI is not set up (or automatic extraction is off for this project).",
        steps: &["Open Settings and choose Source2Viewer-CLI.exe in the Source 2 Viewer CLI field (Settings → Get programs has the download).", "Click Save settings, then try again."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["unsupported or malformed kv3", "decompil"], all: &[],
        cause: "Source 2 Viewer could not read a game file, usually after a Deadlock update.",
        steps: &["Download the latest Source 2 Viewer CLI (Settings → Get programs) and replace the old Source2Viewer-CLI.exe.", "Check for a newer version of this app.", "Build again."],
        action: Some(("Open Settings", "settings")) },
    // deadlock-project PROJECT_NAME_RULE: almost every action checks the project first.
    Rule { any: &["project name must start with a letter or a number"], all: &[],
        cause: "The project name is empty, longer than 41 characters, does not start with a letter or a number, or holds a character a file name cannot have. Letters and numbers of any language are fine.",
        steps: &["Open Character & model and change Project name: start it with a letter or a number, keep it to 41 characters and leave out \\ / : * ? \" < > |.", "Save the project, then try again."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["choose a workspace"], all: &[],
        cause: "No workspace folder is set.",
        steps: &["In Settings, click Detect tools to use the default workspace, or choose a folder.", "Click Save settings."],
        action: Some(("Open Settings", "settings")) },
    Rule { any: &["select an original hero", "choose a hero", "choose the original character"], all: &[],
        cause: "No hero is selected for this mod.",
        steps: &["Open Character & model and pick the hero your mod replaces."],
        action: Some(("Open Character & model", "project")) },
    Rule { any: &["resource compiler failed"], all: &[],
        cause: "The compiler reported an error.",
        steps: &["Open Logs and look for lines with ERROR; they name the file that failed.", "Click Check paths in Settings; every compiler field should be green.", "Missing or unreadable textures: open Appearance & weapons and check the materials listed in the error."],
        action: Some(("Open Logs", "logs")) },
    // The archive below Deadlock installation, which installing and the items file read whatever the field of the archive holds.
    Rule { any: &["could not read the game's own archive in the deadlock installation"], all: &[],
        cause: "The game's own archive (game\\citadel\\pak01_dir.vpk) in the folder chosen as Deadlock installation could not be read: it is damaged, or that folder is not the game's.",
        steps: &["Close Deadlock and let Steam verify the game files, then try again.", "If it still happens, open Settings → Folders and tools and check Deadlock installation: the folder that Steam runs the game from (…\\steamapps\\common\\Deadlock), not a copy of it."],
        action: Some(("Open Settings", "settings")) },
    // The same for every page that reads the archive. Last: a cause of Windows (another program holds it) has its own help.
    Rule { any: &["could not read the game archive"], all: &[],
        cause: "The game's own archive (pak01_dir.vpk) chosen in Settings could not be read: it is another kind of file, or it is damaged.",
        steps: &["Open Settings → Folders and tools and check Deadlock game archive: pak01_dir.vpk inside game\\citadel, not one of the numbered pak01_000.vpk files.", "If it is right, close Deadlock and let Steam verify the game files, then try again."],
        action: Some(("Open Settings", "settings")) },
];

const GENERIC_TOOL: &[&str] = &["Open Logs for the full tool output; the last lines before the failure usually say what is wrong.", "Click Check paths in Settings and fix any field marked red.", "Try again."];
const GENERIC: &[&str] = &["Try again.", "If it keeps happening, open Logs, copy the lines around the failure and send them with the technical details below."];

/// The first rule that knows this text (in lowercase).
fn rule_for(text: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.any.iter().any(|w| text.contains(w)) && r.all.iter().all(|w| text.contains(w)))
}
/// The tab or part of its page where the row a refusal names is changed (`goPage` in App.tsx opens it).
/// None for a text that names no row and for an animation of the Motion page, which has no tabs.
fn row_place(message: &str) -> Option<&'static str> {
    use deadlock_components::row_names;
    Some(match row_names::split(message)?.0 {
        row_names::ICON => "extras:icons",
        row_names::ITEM_ICON => "extras:items",
        row_names::SOUND => "extras:audio",
        row_names::EFFECT => "extras:effects:replace",
        row_names::OBJECT => "extras:objects",
        row_names::ROSTER => "select:roster",
        row_names::ABILITY => "select:abilities",
        _ if of_menu_clip(message) => "select:pose",
        _ => return None,
    })
}
/// The name of the page where the animations of the menu screens, the roster picture and the ability pictures are changed.
const SELECT_SCREEN: &str = "Open Select screen";
/// Whether the row a refusal names is the hero's roster picture or an ability's picture (`icons::of_select_screen`).
fn of_select_screen_picture(message: &str) -> bool {
    use deadlock_components::row_names;
    row_names::split(message).is_some_and(|(kind, _, _)| kind == row_names::ROSTER || kind == row_names::ABILITY)
}
/// Whether the row a refusal names is an animation of a menu screen, as its file name says.
fn of_menu_clip(message: &str) -> bool {
    use deadlock_components::{clip_names, row_names};
    row_names::split(message).is_some_and(|(kind, name, _)| {
        let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
        kind == row_names::ANIMATION && clip_names::describe(file.split('.').next().unwrap_or(file)).name.starts_with("Menu screen")
    })
}

/// Help for an error. `kind` is the AppError kind (cancelled errors get none).
/// A rule whose cause is `@line:<phrase>` shows the message's own sentence that starts
/// with that phrase (it carries numbers only the message knows), first letter capital.
const LINE_CAUSE: &str = "@line:";
fn line_cause(cause: &str, message: &str, details: &str) -> Option<String> {
    let phrase = cause.strip_prefix(LINE_CAUSE)?;
    let line = format!("{message}\n{details}").lines().find_map(|line| line.to_lowercase().find(phrase).and_then(|at| line.get(at..)).map(|rest| rest.trim().to_string()))?;
    let mut chars = line.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

pub fn help(kind: &str, message: &str, details: &str) -> Option<Help> {
    if kind == "cancelled" {
        return None;
    }
    // A row's refusal is known by "integrity check failed: animation " and the like: also where only its
    // sentence was handed on.
    let of_row = if deadlock_components::row_names::split(message).is_some() { format!("\nIntegrity check failed: {message}") } else { String::new() };
    let text = format!("{message}\n{details}{of_row}").to_lowercase();
    if let Some(rule) = rule_for(&text) {
        let on_select_screen = of_select_screen_picture(message);
        let step = |step: &'static str| SELECT_SCREEN_STEPS.iter().find(|(general, _)| on_select_screen && *general == step).map_or(step, |(_, own)| *own);
        return Some(Help {
            cause: if rule.cause.starts_with(LINE_CAUSE) { line_cause(rule.cause, message, details).unwrap_or_else(|| message.into()) } else { rule.cause.into() },
            steps: rule.steps.iter().map(|s| step(s).into()).collect(),
            action: rule
                .action
                .map(|(label, page)| match row_place(message) {
                    // Only a button that opens the page of such rows goes to the row's own place, and it is
                    // called by the page of that place.
                    Some(place) if place.starts_with("select:") && (page == "extras" || page == "motion" && rule.steps.contains(&FIND_CLIP)) => (SELECT_SCREEN, place),
                    Some(place) if page == "extras" && place.starts_with("extras:") => (label, place),
                    _ => (label, page),
                })
                .map(|(label, page)| HelpAction { label: label.into(), page: page.into() }),
        });
    }
    let (cause, steps) = match kind {
        "tool" => ("An external tool stopped with an error.", GENERIC_TOOL),
        "validation" => return None,
        _ => ("Something unexpected went wrong.", GENERIC),
    };
    Some(Help { cause: cause.into(), steps: steps.iter().map(|s| (*s).into()).collect(), action: (kind == "tool").then(|| HelpAction { label: "Open Logs".into(), page: "logs".into() }) })
}

/// An error's title and help in another interface language. A piece without an entry (a
/// title or a cause built from the error's own names, paths or numbers) keeps its English.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Shown {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<Help>,
}

/// The interface language whose words `troubleshooting.zh-CN.json` holds (the page's id).
pub const CHINESE: &str = "zh-CN";
fn chinese() -> &'static BTreeMap<String, String> {
    static CHINESE_TEXT: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    CHINESE_TEXT.get_or_init(|| serde_json::from_str(include_str!("troubleshooting.zh-CN.json")).expect("troubleshooting.zh-CN.json is a map of texts"))
}
fn in_chinese(english: &str) -> Option<&'static str> {
    chinese().get(english).map(String::as_str)
}
/// How a title that names its row is built (`row_names::split`).
fn row_title(kind: &str) -> String {
    format!("{kind} {{name}}: {{reason}}")
}
/// An error's title in Chinese: a fixed title, also behind the name of its row.
fn title_in_chinese(message: &str) -> Option<String> {
    in_chinese(message).map(str::to_string).or_else(|| {
        let (kind, name, reason) = deadlock_components::row_names::split(message)?;
        Some(in_chinese(&row_title(kind))?.replace("{reason}", in_chinese(reason)?).replace("{name}", name))
    })
}

/// The title and help of an error in the other interface languages, by language id (empty
/// when no piece has a translation). The page draws the one of its language.
pub fn translations(message: &str, help: Option<&Help>) -> BTreeMap<String, Shown> {
    let piece = |english: &str| in_chinese(english).map_or_else(|| english.to_string(), str::to_string);
    let shown = Shown {
        message: title_in_chinese(message),
        help: help.map(|help| Help {
            cause: piece(&help.cause),
            steps: help.steps.iter().map(|step| piece(step)).collect(),
            action: help.action.as_ref().map(|action| HelpAction { label: piece(&action.label), page: action.page.clone() }),
        }),
    };
    let mut all = BTreeMap::new();
    if shown.message.is_some() || shown.help.as_ref().is_some_and(|chinese| Some(chinese) != help) {
        all.insert(CHINESE.to_string(), shown);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page(message: &str) -> Option<String> {
        help("validation", message, "").and_then(|h| h.action).map(|a| a.page)
    }
    /// Every help button names its page as the sidebar does, and no help text names
    /// a page or a button the app no longer has (rename a page in `App.tsx` and the
    /// rules that send the user there fail here).
    #[test]
    fn help_names_the_pages_and_buttons_the_app_has() {
        let app = include_str!("../../src/App.tsx");
        let retired = ["Model preparation", "Use prepared model", "click Convert", "Click Convert", "Convert, then", "Source orientation", "Save log)", "Run Analyze", "in Setup", "In Setup", "Setup →", "Open Setup", "Conversion review"];
        for rule in RULES {
            let texts = std::iter::once(rule.cause).chain(rule.steps.iter().copied()).chain(rule.action.map(|(label, _)| label));
            for text in texts {
                for name in retired {
                    assert!(!text.contains(name), "help names {name}, which the app no longer has: {text}");
                }
            }
            let Some((label, page)) = rule.action else { continue };
            match page {
                // Not in the sidebar: the page of the same name, opened from Settings by this button.
                "setup" => {
                    assert!(include_str!("../../src/setup/SetupPage.tsx").contains("'Model tool setup'") && include_str!("../../src/components/SettingsPage.tsx").contains("'Set up model compiler…'"));
                    assert!(["Open Model tool setup", "Set up model compiler"].contains(&label), "{label}");
                }
                "mapping" => {
                    assert!(app.contains("{id:'mapping',label:STEP_NAMES.meshMapping,"), "App.tsx names the mapping step otherwise");
                    assert_eq!(label, format!("Open {}", deadlock_preparation::page_names::MESH_MAPPING_STEP));
                }
                // A tab of Physics & preview: the app opens the page, then the tab (goPage).
                "physics:parts" => {
                    assert!(app.contains("{id:'physics',label:m('Physics & preview'),") && app.contains("split(':')") && app.contains("openPhysicsTab(tab)"));
                    assert!(include_str!("../../src/components/CustomizationPages.tsx").contains("id:'parts',label:t('Moving parts')"), "Physics & preview has no Moving parts tab");
                    assert_eq!(label, "Open Moving parts");
                }
                _ => {
                    let page = page.split(':').next().unwrap();
                    let name = label.strip_prefix("Open ").unwrap_or_else(|| panic!("the button {label} does not open a page by its name"));
                    assert!(app.contains(&format!("{{id:'{page}',label:m('{name}'),")), "the sidebar has no page {page} named {name}");
                }
            }
        }
    }
    /// A help button opens the tab or part of the row its message names, and every place a button
    /// names is there: a tab renamed in the page's source fails here.
    #[test]
    fn a_help_button_opens_the_place_of_the_row_it_names() {
        use deadlock_components::row_names;
        // `goPage` hands the tab to the helper that selects it by the ids of the pages' tab rows.
        let opener = include_str!("../../src/helpPlaces.ts");
        assert!(include_str!("../../src/App.tsx").contains("openPageTab(page, tab, view)"));
        let extras = include_str!("../../src/extras/ExtrasPage.tsx");
        let select = include_str!("../../src/selectscreen/SelectScreenPage.tsx");
        let effects = include_str!("../../src/extras/Effects.tsx");
        assert!(opener.contains("extras: 'extras', select: 'ss', prepare: 'prep'") && extras.contains("`extras-tab-${id}`") && select.contains("base=\"ss\""));
        let there = |target: &str| {
            let mut parts = target.split(':');
            let (page, tab, view) = (parts.next().unwrap(), parts.next().unwrap(), parts.next());
            match page {
                "extras" => assert!(extras.contains(&format!("place(\"{tab}\", ")), "Extras has no tab {tab}"),
                "select" => assert!(select.contains(&format!("{{id: '{tab}', mark: ")), "Select screen has no part {tab}"),
                "motion" => assert!(tab == "others" && opener.contains("'motion-other-rows'") && include_str!("../../src/motion/MotionPage.tsx").contains("id=\"motion-other-rows\"")),
                "physics" => assert!(include_str!("../../src/components/CustomizationPages.tsx").contains(&format!("id:'{tab}',label:"))),
                "prepare" => assert!(include_str!("../../src/preparation/PreparationPage.tsx").contains(&format!("<StudioTabPanel base=\"prep\" id=\"{tab}\""))),
                "appearance" => assert!(opener.contains(".appearance-places [id$=") && include_str!("../../src/components/Appearance.tsx").contains(&format!("{{id: '{tab}', label: "))),
                _ => panic!("no tabs of {page} are known: {target}"),
            }
            if let Some(view) = view {
                assert!(page == "extras" && tab == "effects" && opener.contains(".effects-view-switch [data-view=") && effects.contains("data-view={key}"), "{target}");
                assert!(effects.contains(&format!("type EffectsView = \"colors\" | \"{view}\"")), "Effects has no view {view}");
            }
        };
        let page_of = |message: &str| crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.into())).help.and_then(|h| h.action).unwrap_or_else(|| panic!("no button for {message}")).page;
        for kind in row_names::KINDS {
            let (file, place) = match kind {
                row_names::ICON => ("panorama/images/a.vtex_c", "extras:icons"),
                row_names::ITEM_ICON => ("panorama/images/a.vtex_c", "extras:items"),
                row_names::ANIMATION => ("models/heroes/a/ui_hero_info.vnmclip_c", "select:pose"),
                row_names::EFFECT => ("particles/a.vpcf_c", "extras:effects:replace"),
                row_names::SOUND => ("sounds/a.vsnd_c", "extras:audio"),
                row_names::OBJECT => ("models/a.vmdl", "extras:objects"),
                row_names::ROSTER => ("panorama/images/a.vtex_c", "select:roster"),
                row_names::ABILITY => ("panorama/images/a.vtex_c", "select:abilities"),
                _ => panic!("{kind} rows have no place"),
            };
            there(place);
            let reason = match kind {
                row_names::OBJECT => "Choose a file for each enabled ability object",
                row_names::ANIMATION => r"C:\files\a.vnmclip_c: The system cannot find the file specified. (os error 2)",
                _ => "Add a source file for each enabled character replacement",
            };
            assert_eq!(page_of(&format!("{kind} {file}: {reason}")), place);
        }
        // An animation that is not one of a menu screen has a page without tabs.
        assert_eq!(page_of(r"Animation models/heroes/a/run.vnmclip_c: C:\files\a.vnmclip_c: The system cannot find the file specified. (os error 2)"), "motion");
        // A row without a file or a clip is in no list, a menu screen's neither: Other saved rows has it.
        for clip in ["models/heroes/a/run.vnmclip_c", "models/heroes/a/ui_hero_info.vnmclip_c", "ui_hero_info.glb", "3"] {
            for reason in [deadlock_components::service::NO_FILE, deadlock_components::service::NO_DESTINATION] {
                assert_eq!(page_of(&format!("Animation {clip}: {reason}")), "motion:others");
            }
        }
        there("motion:others");
        // A message that names no row opens the page as it opens by itself.
        assert_eq!(page_of("Add a source file for each enabled character replacement"), "extras");
        // A row's name does not turn a button of another page.
        assert_eq!(page_of("Sound sounds/a.vsnd_c: The hero tags changed since this mod was built."), "build");
        for rule in RULES {
            if let Some((_, target)) = rule.action.filter(|(_, target)| target.contains(':')) {
                there(target);
            }
        }
    }
    /// A file the project names outside the extras that is gone: the message says which one and where it was, and the help
    /// leads to the place where it is chosen, never to Settings.
    #[test]
    fn a_file_of_the_project_that_is_gone_leads_to_the_place_where_it_is_chosen() {
        let why = "The system cannot find the file specified. (os error 2)";
        for (message, label, target, words) in [
            (format!(r"The model file cannot be opened: C:\files\figure.fbx: {why}"), "Open Character & model", "project", vec!["Your model", "Choose another model", "choose it again", "Load and check only"]),
            (format!(r"The gun file cannot be opened: C:\files\gun.fbx: {why}"), "Open Prepare model", "prepare:weapon", vec!["Gun from another file (optional)", "choose it again", "clear the field", "Load and check only"]),
            (format!(r"The garment file cannot be opened: C:\files\coat.fbx: {why}"), "Open Physics & preview", "physics:cloth", vec!["Additional garment", "choose it again", "Include an added garment", "Load and check only"]),
            (format!(r"The file of attached prop 2 cannot be opened: C:\files\hat.fbx: {why}"), "Open Appearance & weapons", "appearance:accessories", vec!["Attached props", "choose it again", "remove the prop", "Load and check only"]),
            (format!(r"The tested cloth model cannot be opened: C:\files\cloth.vmdl_c: {why}"), "Open Physics & preview", "physics:cloth", vec!["Tested cloth setup", "Tested compiled model", "Use tested hair and cloth physics"]),
            (format!(r"Could not load alternate-form project C:\files\form.dmb.json: {why}"), "Open Appearance & weapons", "appearance:accessories", vec!["Alternate forms", "Heroes whose gun is its own model", "remove the form"]),
            (format!(r"The texture chosen for materials/skin.vmat (color) cannot be opened: C:\files\skin.png: {why}"), "Open Appearance & weapons", "appearance:materials", vec!["Materials", "choose it again", "Prepare model again"]),
        ] {
            for message in [message.clone(), message.replace("(os error 2)", "(os error 3)")] {
                let found = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone())).help.unwrap_or_else(|| panic!("no help for {message}"));
                let steps = found.steps.join(" ");
                assert!(words.iter().all(|w| steps.contains(w)) && steps.contains("Put the file back"), "{message}: {steps}");
                assert!(found.cause.contains("moved, renamed or deleted"), "{message}: {}", found.cause);
                assert_eq!(found.action.map(|a| (a.label, a.page)), Some((label.into(), target.into())), "{message}");
            }
        }
        // The names of the steps are the pages' own.
        for (page, names) in [
            (include_str!("../../src/components/ProjectOverview.tsx"), vec!["Your model", "Choose another model…"]),
            (include_str!("../../src/preparation/WeaponPanel.tsx"), vec!["Gun from another file (optional)"]),
            (include_str!("../../src/components/CustomizationPages.tsx"), vec!["Additional garment", "Include an added garment", "Tested cloth setup", "Tested compiled model", "Use tested hair and cloth physics"]),
            (include_str!("../../src/components/Equipment.tsx"), vec!["Attached props", "Alternate forms"]),
            (include_str!("../../src/components/Appearance.tsx"), vec!["Materials", "Accessories & props", "Heroes whose gun is its own model"]),
        ] {
            for name in names {
                assert!(page.contains(&format!("t('{name}')")), "the page has no {name}");
            }
        }
    }
    /// A file that went away after the model was checked did not change: its help leads to the place where it is chosen,
    /// and that of a changed one to the check.
    #[test]
    fn a_file_that_went_away_after_the_check_leads_to_the_place_where_it_is_chosen() {
        use deadlock_preparation::provenance::{CHECK_AGAIN, GUN_FILE_CHANGED, GUN_FILE_GONE, SOURCE_FILE_CHANGED, SOURCE_FILE_GONE};
        for (message, page, cause) in [
            (format!(r"{GUN_FILE_GONE}: C:\files\gun.fbx. Put it back."), "prepare:weapon", "moved, renamed or deleted"),
            (format!(r"{SOURCE_FILE_GONE}: C:\files\coat.fbx (a file of the added garment). Put it back."), "physics:cloth", "moved, renamed or deleted"),
            (format!(r"{SOURCE_FILE_GONE}: C:\files\hat.fbx (a file of attached prop 2). Put it back."), "appearance:accessories", "moved, renamed or deleted"),
            (format!(r"{GUN_FILE_CHANGED}: C:\files\gun.fbx. {CHECK_AGAIN}"), "prepare", "was changed after the app last checked"),
            (format!(r"{SOURCE_FILE_CHANGED}: C:\files\hat.fbx (a file of attached prop 2). {CHECK_AGAIN}"), "prepare", "must be checked again"),
        ] {
            let found = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone())).help.unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.cause.contains(cause), "{message}: {}", found.cause);
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some(page), "{message}");
        }
    }
    /// What the check of a model says itself about the garment, the gun file and a prop, and the build about a prop no part
    /// shows: the sentence is the message, and the help leads to the place of the choice.
    #[test]
    fn the_app_s_own_checks_of_a_garment_a_gun_and_a_prop_have_help() {
        use deadlock_preparation::service::{prop_is_model, prop_not_rigid, prop_without_bone, GARMENT_IS_MODEL, GARMENT_SIMULATED, GUN_IS_MODEL};
        for (sentence, page, step) in [
            (GARMENT_SIMULATED.to_owned(), "physics:cloth", "Garment movement"),
            (GARMENT_IS_MODEL.to_owned(), "physics:cloth", "Include an added garment"),
            (GUN_IS_MODEL.to_owned(), "prepare:weapon", "Clear the field"),
            (prop_without_bone(2), "appearance:accessories", "Choose a bone"),
            (prop_is_model(2), "appearance:accessories", "holds only the prop"),
            (prop_not_rigid(2), "appearance:accessories", "delete the armature"),
            (format!("{}: prop_01_Cone", deadlock_pipeline::inspect::PROP_NOT_MAPPED), "mapping", "Not shown in game"),
        ] {
            let shown = crate::app::AppError::from(deadlock_core::CoreError::Integrity(sentence.clone()));
            assert_eq!(shown.message, sentence);
            // The Gun tab is there only once the model is checked.
            assert!(!sentence.contains("Gun tab"), "{sentence}");
            let found = shown.help.unwrap_or_else(|| panic!("no help for {sentence}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{sentence}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some(page), "{sentence}");
        }
    }
    /// A chosen file that is none, a folder or of another kind: the message names it, and the help leads to where it is chosen.
    #[test]
    fn a_chosen_file_that_is_no_model_leads_to_the_place_where_it_is_chosen() {
        use deadlock_preparation::source::Chosen;
        for (chosen, page, step) in [(Chosen::Model, "project", "Choose model file…"), (Chosen::Gun, "prepare:weapon", "clear the field"),
            (Chosen::Garment, "physics:cloth", "Include an added garment"), (Chosen::Prop(2), "appearance:accessories", "remove the prop")] {
            for sentence in [chosen.not_chosen(), format!(r"{}: C:\files\models", chosen.is_folder()), format!(r"{}: C:\files\hat.png", chosen.other_kind())] {
                let shown = crate::app::AppError::from(deadlock_core::CoreError::Integrity(sentence.clone()));
                assert_eq!(shown.message, sentence);
                let found = shown.help.unwrap_or_else(|| panic!("no help for {sentence}"));
                assert!(found.cause.contains("a folder or a file of another kind") && found.steps.iter().any(|s| s.contains(step)), "{sentence}: {found:?}");
                assert_eq!(found.action.map(|a| a.page).as_deref(), Some(page), "{sentence}");
            }
        }
    }
    /// A garment that Blender's worker refuses, as the page gets it: worker.py's sentence is the message, what Blender wrote
    /// stays in the details, and the help is about the garment.
    #[test]
    fn a_garment_with_unweighted_vertices_says_so() {
        let worker = include_str!("../crates/deadlock-preparation/resources/blender/worker.py");
        assert!(worker.contains("'Clothing has unweighted vertices: '+obj.name+") && worker.contains("'. Weight the fitted garment to the same source rig in Blender before importing.'"), "worker.py raises another sentence");
        let sentence = "Clothing has unweighted vertices: Cone. Weight the fitted garment to the same source rig in Blender before importing.";
        let shown = crate::app::AppError::from(deadlock_core::CoreError::Integrity(format!("{sentence}\n{}\nTool C:\\Blender\\blender.exe failed (exit code 23).\nstderr:\nValueError: {sentence}", deadlock_preparation::blender::REFUSED)));
        assert_eq!(shown.message, sentence);
        assert!(shown.details.contains("exit code 23"), "{}", shown.details);
        let found = shown.help.unwrap();
        assert!(found.cause.contains("garment") && found.steps.iter().any(|s| s.contains("Additional garment")), "{found:?}");
        assert_eq!(found.action.map(|a| a.page).as_deref(), Some("physics:cloth"));
    }
    /// What Blender's scripts refuse is the message now, not only a line of the details: a sentence with a rule of its own keeps
    /// it, and any other gets the rule that says the message is the reason, not that Blender stopped.
    #[test]
    fn what_blender_refuses_keeps_its_own_help() {
        let own = ["This model has shape keys and no choice for them. On Prepare model, open the Shape keys tab", "Face in the game: the blink cannot be made from the shape key Face/Blink: its mesh is not part of the converted model.",
            "Face in the game: the mouth cannot be made from the shape key Face/Open: the hero has no jaw bone of its own.", "Unsupported: cannot isolate one head and two legs.", "Needs review: arms must be separated from the torso.",
            "The shape keys of Face are absolute keys, so an expression cannot be baked from them.", "The expression uses shape keys this model does not have: A/B.", "Joining the gun's parts changed their geometry. On the Gun tab",
            "Model fitting: the model's own arms are made with Preserve source proportions only.", "Model fitting: your model's own arms need a model with its own skeleton.", "Model fitting: your model's own arms are not available on a hero with a long or uneven arm yet.",
            "Feet on the floor -> Shorten or lengthen the legs and Move the whole character up or down cannot be used with a Leg joints choice that puts the legs on the hero's joints: they would", "Feet on the floor -> Shorten the shins works only with Preserve source proportions and a Leg joints choice",
            "Parallel leg joint a must use the same joint as b. Re-detect body mapping before preparation.", "These bones carry the skin of the arms but follow another joint: a. On the Joint matches tab", "Some saved moving parts are no longer found in your model. On the Moving parts tab",
            "Clothing uses a different rest skeleton. Fit"];
        let garment = ["Weighted clothing needs a source character armature.", "The character is unrigged but clothing has an armature. Use", "Character and clothing together exceed the five million preparation vertex limit.", "The fitted clothing Blender file must contain one scene."];
        let other = ["No armature: switch to Unrigged Humanoid.", "This Blender file uses linked libraries. In a separate source copy", "An attached prop must be a rigid mesh without an armature.", "Unsupported: multiple armatures affect the same character mesh. Body", "The gun file has no scene."];
        let run = |said: &str| format!("Tool C:\\Program Files\\Blender Foundation\\Blender 5.2\\blender.exe failed (exit code 23).\nstderr:\nTraceback (most recent call last):\n  File \"worker.py\", line 1\nrefusals.Refused: {said}");
        let now = |said: &str| crate::app::AppError::from(deadlock_core::CoreError::Integrity(format!("{said}\n{}\n{}", deadlock_preparation::blender::REFUSED, run(said)))).help.unwrap();
        let general = help("tool", "External tool failed", &run("list index out of range")).unwrap();
        assert!(general.cause.starts_with("Blender stopped"));
        for said in own {
            let before = help("tool", "External tool failed", &run(said)).unwrap();
            assert_ne!(before.cause, general.cause, "{said}");
            assert_eq!(now(said), before, "{said}");
        }
        for said in garment { assert_eq!(now(said).action.map(|a| a.page).as_deref(), Some("physics:cloth"), "{said}"); }
        for said in other {
            let found = now(said);
            assert!(found.cause.contains("the message says what it is"), "{said}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"), "{said}");
        }
    }
    /// Whatever row a message names and whatever rule knows its sentence: the button is called by the
    /// page it opens.
    #[test]
    fn a_help_button_is_called_by_the_page_it_opens() {
        use deadlock_components::row_names;
        let mut names = std::collections::BTreeMap::<&str, std::collections::BTreeSet<&str>>::new();
        for (label, target) in RULES.iter().filter_map(|rule| rule.action) {
            names.entry(target.split(':').next().unwrap()).or_default().insert(label);
        }
        // Only these two have a second name, by a tab of the page or by what is done there; no row leads to them.
        assert_eq!(names.iter().filter(|(_, labels)| labels.len() > 1).map(|(page, _)| *page).collect::<Vec<_>>(), ["physics", "setup"], "{names:?}");
        let mut wrong = vec![];
        for rule in RULES {
            let sentence = [&rule.any[..1], rule.all].concat().join(" ");
            for kind in row_names::KINDS {
                let files: &[&str] = if kind == row_names::ANIMATION { &["models/heroes/a/run.vnmclip_c", "models/heroes/a/ui_hero_info.vnmclip_c"] } else { &["a/b.vtex_c"] };
                for file in files {
                    let message = format!("{kind} {file}: {sentence}");
                    assert_eq!(row_names::split(&message).map(|(k, f, _)| (k, f)), Some((kind, *file)));
                    let prefixed = format!("Integrity check failed: {message}");
                    // The bare sentence, the sentence with the error's own words before it, and the two as the app shows them.
                    for (title, details) in [(&message, ""), (&prefixed, ""), (&message, prefixed.as_str())] {
                        if let Some(button) = help("validation", title, details).and_then(|h| h.action) {
                            if !names.get(button.page.split(':').next().unwrap()).is_some_and(|labels| labels.contains(button.label.as_str())) {
                                wrong.push(format!("{} -> {}: {title} | {details}", button.label, button.page));
                            }
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} buttons with another page's name:\n{}", wrong.len(), wrong.join("\n"));
        // A row's animation is on no tab of Extras: without the error's own words before it, too.
        for clip in ["run", "ui_hero_info"] {
            let found = help("validation", &format!("Animation models/heroes/a/{clip}.vnmclip_c: {}", deadlock_components::service::NO_FILE), "").unwrap();
            assert_eq!((found.steps[0].as_str(), found.action.unwrap().page.as_str()), (FIND_OTHER_ROW, "motion:others"));
        }
    }
    /// How messages and page hints once pointed at pages the app has since renamed: the
    /// model is prepared on Prepare model (its button Prepare model, its tab Fit & review),
    /// and the paths are chosen on Settings.
    const RETIRED_PAGE_POINTERS: &[&str] = &[
        "in Setup", "In Setup", "under Setup", "Setup →", "Open Setup",
        "Model preparation →", "In Model preparation", "Open Model preparation", "run Model preparation",
        "Conversion review", "Convert the source again", "use the prepared model", "Use prepared model",
        "convert again", "and convert, then", "when you convert",
        "Advanced configuration →", "under Advanced configuration", "Scan ModelDoc classes", "Settings → Packaging",
    ];
    /// The twin of the test above for the messages of the backend, the Blender scripts and
    /// the pages' own hints and buttons: no line of the program (comments and tests aside)
    /// points at a page by a name the app no longer has.
    #[test]
    fn messages_and_page_hints_name_the_pages_the_app_has() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut folders = vec![root.join("src"), root.join("crates"), root.join("../src")];
        let mut found = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())) {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if path.is_dir() {
                    if !["target", "tests", "fixtures", "examples", "locales", "node_modules"].contains(&name.as_str()) { folders.push(path); }
                    continue;
                }
                // This file's rules are read by the test above (and its list holds the old names).
                let code = [".rs", ".ts", ".tsx", ".py"].iter().any(|end| name.ends_with(end));
                if !code || name.contains(".test.") || name == "troubleshooting.rs" { continue; }
                let text = std::fs::read_to_string(&path).unwrap();
                for (number, line) in text.lines().enumerate() {
                    if ["//", "/*", "*", "#"].iter().any(|mark| line.trim_start().starts_with(mark)) { continue; }
                    for phrase in RETIRED_PAGE_POINTERS.iter().filter(|phrase| line.contains(*phrase)) {
                        found.push(format!("{}:{}: {phrase}", path.display(), number + 1));
                    }
                }
            }
        }
        assert!(found.is_empty(), "these lines name a page by a name the app no longer has: {found:#?}");
    }
    /// The messages that now send the user to Settings, Fit & review or the Prepare model
    /// button keep the help they had: each sentence is the program's own (read from its
    /// file), and the page its help opens (None: a message without help).
    #[test]
    fn messages_that_name_renamed_pages_keep_their_help() {
        let integrity: &[(&str, &str, Option<&str>)] = &[
            (include_str!("../crates/deadlock-components/src/service.rs"), "Choose the current Deadlock pak01_dir.vpk in Settings to find and verify character extras.", None),
            (include_str!("../crates/deadlock-components/src/service.rs"), "Choose the Community SDK folder (Reduced CSDK 13) in Settings to compile these image formats.", Some("settings")),
            (include_str!("../crates/deadlock-materials/src/cache.rs"), "Select resourcecompiler.exe in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-tools/src/compiler.rs"), "Select resourcecompiler.exe in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-materials/src/native_paths.rs"), "Move the Community SDK folder to a shorter path (for example C:\\\\CSDK13) and choose it again in Settings, or give the material a shorter name in Blender and prepare the model again.", None),
            (include_str!("../crates/deadlock-pipeline/src/ability_objects.rs"), "Select Source2Viewer CLI in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-tools/src/compiler.rs"), "Select Source2Viewer CLI in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-pipeline/src/ability_objects.rs"), "Choose a workspace in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-pipeline/src/workspace.rs"), "Choose a workspace in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-pipeline/src/prepare.rs"), "Choose the Community SDK folder (Reduced CSDK 13) in Settings.", Some("settings")),
            (include_str!("../crates/deadlock-pipeline/src/sources.rs"), "Select Deadlock's pak01_dir.vpk in Settings, or import a decompiled source folder.", Some("settings")),
            (include_str!("../crates/deadlock-preview/src/gltf.rs"), "Configure Blender in Settings to preview Blender or FBX sources", None),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Choose a supported Arm skinning option in Fit & review.", Some("prepare")),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Choose a supported Model fitting option in Fit & review.", Some("prepare")),
            (include_str!("../crates/deadlock-preparation/src/service.rs"), "Blender did not return a weapon fit. Click Prepare model again.", None),
            ("", crate::clips::CLIPS_NO_GAME, None),
            ("", crate::hero_tags::TAGS_NO_GAME, Some("settings")),
            ("", crate::items::ITEMS_NO_GAME, Some("settings")),
            ("", deadlock_components::map_pictures::MAP_NO_GAME, Some("settings")),
            ("", crate::objects::OBJECTS_NO_GAME, Some("settings")),
        ];
        for (source, message, page) in integrity {
            assert!(source.is_empty() || source.contains(message), "not the program's sentence: {message}");
            let message = message.replace("\\\\", "\\");
            let found = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone())).help;
            assert_eq!(found.map(|h| h.action.map(|a| a.page)), page.map(|p| Some(p.to_owned())), "{message}");
        }
        // Errors the app makes itself, with their details.
        let app: &[(&str, &str, &str)] = &[
            (include_str!("catalogs.rs"), "Choose the original game VPK in Settings", "No game VPK is configured."),
            (include_str!("preparation.rs"), "Select the original compiled hero", "Choose the current game VPK in Settings or the offline original compiled model."),
        ];
        for (source, message, details) in app {
            assert!(source.contains(message) && source.contains(details), "not the program's sentence: {message} / {details}");
            assert!(help("validation", message, details).is_none(), "{message}");
        }
        assert!(include_str!("../../src/extras/objectTypes.ts").contains(crate::objects::OBJECTS_NO_GAME));
    }
    /// Building, packing and installing the mod, and finding a free VPK slot: each
    /// message says what is wrong in the user's words and what to do, and its help opens
    /// the page of the fix. Each sentence is the program's own (`fragment`, read from its
    /// file), tested as the user sees it (`message`, with a sample path where it has one).
    #[test]
    fn build_and_install_messages_say_what_to_do() {
        const BUILD: &str = include_str!("../crates/deadlock-pipeline/src/build.rs");
        const PACKAGE: &str = include_str!("../crates/deadlock-pipeline/src/package.rs");
        const AGAIN: &str = "Build the mod again on Build & install, then install it.";
        let integrity: &[(&str, &str, String, Option<&str>)] = &[
            (BUILD, "Package a VPK after validation is on but Compile replacement model is off, so the mod would hold an old compiled model. Switch on Compile replacement model under Build & install → Customize build → Output settings, then build again.", String::new(), Some("build")),
            (BUILD, "and the build was not allowed to replace it. Click Build mod on Build & install again: it replaces the project's own output.", r"This project's output folder already holds C:\Work\project\output\pak05_dir.vpk, and the build was not allowed to replace it. Click Build mod on Build & install again: it replaces the project's own output.".into(), Some("build")),
            (PACKAGE, "and the build was not allowed to replace it. Click Build mod on Build & install again: it replaces the project's own output.", String::new(), Some("build")),
            (BUILD, "A file the build made for the model changed while the model compiled (another program wrote into the workspace folder). Build again, and leave the workspace folder alone until the build ends.", String::new(), Some("build")),
            (BUILD, "The project changed since this mod was built (its hero, its model or its extras), or the mod was built by an older version of the app. ", format!("The project changed since this mod was built (its hero, its model or its extras), or the mod was built by an older version of the app. {AGAIN}"), Some("build")),
            (BUILD, "The game's hero model changed since this mod was built (Deadlock was updated). ", format!("The game's hero model changed since this mod was built (Deadlock was updated). {AGAIN}"), Some("build")),
            (BUILD, "The chosen VPK is not the last build of this project, or it changed since this mod was built. ", format!("The chosen VPK is not the last build of this project, or it changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The game's hero model changed while the mod was being installed (Deadlock was updated meanwhile). ", format!("The game's hero model changed while the mod was being installed (Deadlock was updated meanwhile). {AGAIN}"), Some("build")),
            (BUILD, "\"A replacement on {place} that is switched on{name} has no game file chosen to replace. Choose what it replaces there or switch it off, then build again.\"", "A replacement on Extras → Sounds that is switched on (my_voice.wav) has no game file chosen to replace. Choose what it replaces there or switch it off, then build again.".into(), Some("extras")),
            (BUILD, "\"A replacement on {place} that is switched on{name} has no game file chosen to replace. Choose what it replaces there or switch it off, then build again.\"", "A replacement on the Motion page that is switched on (walk.fbx) has no game file chosen to replace. Choose what it replaces there or switch it off, then build again.".into(), Some("motion")),
            (BUILD, "\"Two extras that are switched on replace the same game file ({target}). On Extras, switch one of them off, then build again.\"", "Two extras that are switched on replace the same game file (sounds/sample.vsnd_c). On Extras, switch one of them off, then build again.".into(), Some("extras")),
            (BUILD, "A hero color that is switched on has no material chosen. On Extras → Colors, select its material or switch it off, then build again.", String::new(), Some("extras")),
            (BUILD, "This project leaves out the hero model (Extras → Build options → Include replacement model and textures is off) and no extra is switched on, so there is nothing to build. Switch on an extra on Extras, or include the model, then build again.", String::new(), Some("extras")),
            (BUILD, "The effect edits changed since this mod was built. ", format!("The effect edits changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The ability objects changed since this mod was built. ", format!("The ability objects changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The extras changed since this mod was built. ", format!("The extras changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The renamed items changed since this mod was built. ", format!("The renamed items changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The hero tags changed since this mod was built. ", format!("The hero tags changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The name picture changed since this mod was built. ", format!("The name picture changed since this mod was built. {AGAIN}"), Some("build")),
            (BUILD, "The extras in the chosen VPK are not the ones this mod was built with. ", format!("The extras in the chosen VPK are not the ones this mod was built with. {AGAIN}"), Some("build")),
            (PACKAGE, "Packaging backend is set to valve, but External VPK tool is not a vpk.exe file. Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin, or choose vpk.exe as External VPK tool.", String::new(), Some("settings")),
            (PACKAGE, "The vpk.exe chosen as External VPK tool ran but made no mod file (its output is in Logs). Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin, or choose a working vpk.exe.", String::new(), Some("settings")),
            (PACKAGE, ", which the app does not know. Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin.", "Packaging backend is set to zip, which the app does not know. Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin.".into(), Some("settings")),
            (PACKAGE, "Choose the Deadlock folder in Settings (Deadlock installation) before installing.", String::new(), Some("settings")),
            (PACKAGE, r") has no game\\citadel\\pak01_dir.vpk. Choose the Deadlock folder itself, the one that holds the game folder, then install again.", r"The Deadlock installation in Settings (C:\Games) has no game\citadel\pak01_dir.vpk. Choose the Deadlock folder itself, the one that holds the game folder, then install again.".into(), Some("settings")),
            (PACKAGE, "The chosen VPK does not hold this project's hero model. ", format!("The chosen VPK does not hold this project's hero model. {AGAIN}"), Some("build")),
            (PACKAGE, "The mod file copied into the game's addons folder does not match the built mod (another program or the disk changed it during the copy). Close Deadlock and any mod manager, then install again.", String::new(), Some("build")),
            (PACKAGE, "The copy of the mod does not match the built mod (another program or the disk changed it while it was written). Close Deadlock and any mod manager, then try again.", String::new(), Some("build")),
            (PACKAGE, "The chosen VPK is split into several files, and the app installs only the single-file VPK it builds. ", format!("The chosen VPK is split into several files, and the app installs only the single-file VPK it builds. {AGAIN}"), Some("build")),
            (PACKAGE, ", which is neither in the mod nor in the game (a Deadlock update may have removed it). ", format!("The mod needs materials/sample.vmat_c, which is neither in the mod nor in the game (a Deadlock update may have removed it). {AGAIN}"), Some("build")),
            (PACKAGE, "pak01_dir.vpk is the game's own archive. Choose a VPK slot from 02 to 99 on Build & install, then try again.", String::new(), Some("build")),
            (PACKAGE, ", and replacing it is not allowed. On Build & install, click Choose free slot, or switch on Replace an existing installed VPK at the selected slot (under Replace existing output), then try again.", r"pak05_dir.vpk is already in C:\Games\Deadlock\game\citadel\addons, and replacing it is not allowed. On Build & install, click Choose free slot, or switch on Replace an existing installed VPK at the selected slot (under Replace existing output), then try again.".into(), Some("build")),
        ];
        for (source, fragment, message, page) in integrity {
            assert!(source.contains(fragment), "not the program's sentence: {fragment}");
            let message = if message.is_empty() { fragment.to_string() } else { message.clone() };
            let error = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone()));
            assert_eq!(error.message, message, "the title is the message");
            assert_eq!(error.help.map(|h| h.action.map(|a| a.page)), Some(page.map(|p| p.to_owned())), "{message}");
        }
        assert!(BUILD.contains("pub const BUILD_AGAIN: &str = \"Build the mod again on Build & install, then install it.\";"));
        // The places the extras refusals name, as Extras and the sidebar name them.
        for place in ["(&choices.icons, \"Extras → Icons\")", "(&choices.item_icons, \"Extras → Items\")", "(&choices.animations, \"the Motion page\")", "(&choices.effects, \"Extras → Effects\")", "(&choices.audio, \"Extras → Sounds\")"] {
            assert!(BUILD.contains(place), "build.rs: {place}");
        }
        let extras = include_str!("../../src/extras/models.ts");
        assert!(["title: m(\"Icons\")", "title: m(\"Sounds\")", "title: m(\"Effects\")"].iter().all(|tab| extras.contains(tab)) && include_str!("../../src/extras/ExtrasPage.tsx").contains("{t(\"Items\")}"));
        // The app's own checks of its own work: one honest message, the check's words below.
        let inner = deadlock_core::CoreError::inner("packing the mod", "Published package hash changed.");
        let error = crate::app::AppError::from(inner);
        assert_eq!(error.message, "The app found a fault in its own work while packing the mod. This is not something you did.");
        assert!(error.details.contains("Published package hash changed."), "{}", error.details);
        let found = error.help.expect("inner checks have help");
        assert_eq!(found.action.map(|a| a.page).as_deref(), Some("logs"));
        for (step, check) in [
            ("compiling the model", "Generated proxy changed before compilation."),
            ("checking the mod's files", "Replacement model is absent from frozen package."),
            ("checking the mod's files", "Frozen model differs from validated package bytes."),
            ("checking the mod's files", "Model package requires a fresh original and source contract."),
            ("checking the mod's files", "Frozen package changed during validation."),
            ("checking the mod's files", "Package files have duplicate or case-colliding targets."),
            ("installing the mod", "Installation requires a verified build manifest."),
        ] {
            assert!(BUILD.contains(&format!("CoreError::inner(\"{step}\", \"{check}\")")), "build.rs: {step}: {check}");
        }
        for (step, check) in [
            ("packing the mod", "Published package hash changed."),
            ("checking the compiled files", "Compiled resource exceeds bounded validation size."),
            ("checking the compiled files", "Compiled resource grew beyond validation limit."),
            ("copying the mod", "Output needs a parent folder."),
            ("copying the mod", "Unsupported output filename."),
        ] {
            assert!(PACKAGE.contains(&format!("CoreError::inner(\"{step}\", \"{check}\")")), "package.rs: {step}: {check}");
        }
        // Finding a free VPK slot (vpk_slots.rs): message and details as the app makes them.
        let slots = include_str!("vpk_slots.rs");
        for (message, details, page) in [
            ("Choose the Deadlock folder in Settings (Deadlock installation) to find a free VPK slot", "Settings → Deadlock installation is empty.", Some("settings")),
            ("Every VPK slot from pak02 to pak99 is taken", "The game's addons folder and this project's output folder use every number from 02 to 99 (pak01 is the game's own). Remove a mod you no longer use from the addons folder, or type a VPK slot and switch on Replace an existing installed VPK at the selected slot.", Some("build")),
            ("Could not look for a free VPK slot", "The path of the game's addons folder or of the project's output folder holds characters that are not valid Unicode. Choose a Deadlock installation and a Workspace folder in Settings whose paths use plain characters.", Some("settings")),
            ("Could not look for a free VPK slot: a choice of the project is not valid", "", None),
        ] {
            assert!(slots.contains(message) && slots.contains(details), "not the program's sentence: {message} / {details}");
            let found = help("validation", message, details).unwrap_or_else(|| panic!("no help for {message}"));
            assert_eq!(found.action.map(|a| a.page).as_deref(), page, "{message}");
        }
        assert!(slots.contains("Could not read {text} to find a free VPK slot"));
        let read = help("io", r"Could not read C:\Games\Deadlock\game\citadel\addons to find a free VPK slot", "Access is denied. (os error 5)").unwrap();
        assert_eq!(read.action.map(|a| a.page).as_deref(), Some("build"));
        assert!(slots.contains("\"Looking for a free VPK slot stopped unexpectedly\""));
        // Every control these messages name is on its page.
        let build_page = include_str!("../../src/build/BuildPage.tsx");
        for name in ["Compile replacement model", "Package a VPK after validation", "Customize build", "Output settings", "Build mod", "Choose free slot", "Replace existing output", "Replace an existing installed VPK at the selected slot", "VPK slot", "Install after successful validation and packaging"] {
            assert!(build_page.contains(&format!("t('{name}')")), "Build & install has no {name}");
        }
        let settings = include_str!("../../src/components/SettingsPage.tsx");
        for name in ["Packaging backend", "External VPK tool", "Deadlock installation", "Workspace folder"] {
            assert!(settings.contains(&format!("m('{name}')")), "Settings has no {name}");
        }
        assert!(include_str!("../../src/components/settingsSections.ts").contains("name: m('Advanced')"));
        assert!(include_str!("../../src/App.tsx").contains("[true,m('Expert')]"));
    }
    /// The model compiler's own settings and the Settings places that moved when Settings
    /// became one section at a time (Blender executable is under Folders and tools, the
    /// downloaded model toolset and the compiler choices under Advanced): each message
    /// names the place as Settings shows it, and its help opens the page of the fix.
    #[test]
    fn model_compiler_and_settings_messages_name_the_places_settings_has() {
        const MODELDOC: &str = include_str!("../crates/deadlock-model/src/modeldoc.rs");
        const ADAPTER: &str = include_str!("../crates/deadlock-pipeline/src/compilation.rs");
        const TOOLCHAIN: &str = include_str!("../crates/deadlock-tools/src/toolchain.rs");
        const PREPARATION: &str = include_str!("../crates/deadlock-preparation/src/lib.rs");
        const CHECKS: &str = include_str!("../crates/deadlock-tools/src/setup_checks.rs");
        let classes = "The model compiler could not load these ModelDoc classes: NmSkeletonReference. Its files do not belong together (a model toolset with files copied in from another version). Choose Reduced CSDK 13 as the Community SDK in Settings, or set up the downloaded model toolset again (Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…). Your model and its materials are not the cause.";
        let rows: &[(&str, &str, String, Option<&str>)] = &[
            (MODELDOC, ". Its files do not belong together (a model toolset with files copied in from another version). Choose Reduced CSDK 13 as the Community SDK in Settings, or set up the downloaded model toolset again (Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…). Your model and its materials are not the cause.", classes.into(), Some("settings")),
            (include_str!("../crates/deadlock-model/tests/fixtures/reference.json"), classes, String::new(), Some("settings")),
            (MODELDOC, "The app could not tell which ModelDoc format the model compiler reads (compiler-format.json in the saved log shows its answer). Choose Reduced CSDK 13 as the Community SDK in Settings; with a downloaded model toolset, set ModelDoc format (Settings → Advanced, in Expert) to 40 or 41 only when the compiler's own messages name it. No model or input files were changed.", String::new(), Some("settings")),
            (MODELDOC, "The app could not tell which ModelDoc format the model compiler reads. Choose Reduced CSDK 13 as the Community SDK in Settings. No model or input files were changed.", String::new(), Some("settings")),
            (MODELDOC, " format, which the app cannot write. Choose Reduced CSDK 13 as the Community SDK in Settings. No model or input files were changed.", "The model compiler reads the ModelDoc39 format, which the app cannot write. Choose Reduced CSDK 13 as the Community SDK in Settings. No model or input files were changed.".into(), Some("settings")),
            (ADAPTER, "Animation graph mode on the Motion page is Configured adapter, but Animation graph adapter in Settings → Advanced is not a program file. Choose the adapter program there, or choose another Animation graph mode on the Motion page.", String::new(), Some("motion")),
            (ADAPTER, "The program chosen as Animation graph adapter ran but made no compiled model (its output is in Logs). Check that program, or choose another Animation graph mode on the Motion page.", String::new(), Some("motion")),
            (ADAPTER, "The program chosen as Animation graph adapter made a compiled model without model data. Check that program, or choose another Animation graph mode on the Motion page.", String::new(), Some("motion")),
            (TOOLCHAIN, ", which the app does not know. Switch the top bar to Expert, open Settings → Advanced and set Model compiler backend back to auto.", "Model compiler backend is set to ag2, which the app does not know. Switch the top bar to Expert, open Settings → Advanced and set Model compiler backend back to auto.".into(), Some("settings")),
            (TOOLCHAIN, " Open Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…, download or verify the toolset, then click Use this toolset in settings and save.", r"Model compiler is missing: C:\Tools\toolset\game\bin\win64\resourcecompiler.exe. Open Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…, download or verify the toolset, then click Use this toolset in settings and save.".into(), Some("settings")),
            (TOOLCHAIN, "The model toolset's compiler belongs only under Settings → Advanced → Downloaded model toolset (older setups).", r"Settings → Resource compiler points outside the Community SDK (C:\Tools\toolset\game\bin\win64\resourcecompiler.exe). Use the SDK's own compiler, C:\CSDK13\game\bin\win64\resourcecompiler.exe. The model toolset's compiler belongs only under Settings → Advanced → Downloaded model toolset (older setups).".into(), Some("settings")),
            (CHECKS, "An already downloaded model toolset can still be chosen under Settings → Advanced → Downloaded model toolset (older setups).", "The model compiler is not set up. Reduced CSDK 12 cannot compile hero models; Reduced CSDK 13 replaces it and compiles materials and the hero model, so choose it as the Community SDK. An already downloaded model toolset can still be chosen under Settings → Advanced → Downloaded model toolset (older setups).".into(), Some("settings")),
        ];
        for (source, fragment, message, page) in rows {
            assert!(source.contains(fragment), "not the program's sentence: {fragment}");
            let message = if message.is_empty() { fragment.to_string() } else { message.clone() };
            let found = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone())).help;
            assert_eq!(found.map(|h| h.action.map(|a| a.page)), Some(page.map(|p| p.to_owned())), "{message}");
        }
        // A Blender path that is missing or wrong: the title preparation.rs gives, the
        // message as details; the help names the place Settings shows the field.
        for (title, error) in [
            ("Blender is not configured", deadlock_preparation::Error::BlenderNotConfigured),
            ("Blender executable not found", deadlock_preparation::Error::BlenderNotFound(r"C:\Blender\blender.exe".into())),
        ] {
            let details = error.to_string();
            assert!(details.contains("Open Settings → Folders and tools") || details.contains("open Settings → Folders and tools"), "{details}");
            assert!(PREPARATION.contains("choose blender.exe as Blender executable (or click Detect tools)"));
            let found = help("validation", title, &details).unwrap();
            assert!(found.steps.iter().any(|s| s.contains("Settings → Folders and tools → Blender executable")), "{found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("settings"));
        }
        // The setup check's own line on the Resource compiler field, and Validate Blender's refusal.
        assert!(CHECKS.contains("the model compiler goes under Settings → Advanced → Downloaded model toolset (older setups)."));
        assert!(include_str!("diagnostics.rs").contains("Open Settings → Folders and tools, choose blender.exe as Blender executable, then click Save settings."));
        assert!(include_str!("../crates/deadlock-tools/src/detection.rs").contains("(Settings → Advanced → Downloaded model toolset (older setups))"));
        // Every place these messages name is on its page.
        let settings = include_str!("../../src/components/SettingsPage.tsx");
        for name in ["Model compiler backend", "ModelDoc format", "Animation graph adapter", "Blender executable", "Model compiler executable"] {
            assert!(settings.contains(&format!("m('{name}')")), "Settings has no {name}");
        }
        for name in ["Downloaded model toolset (older setups)", "Set up model compiler…", "Detect tools", "Save settings"] {
            assert!(settings.contains(&format!("t('{name}')")), "Settings has no {name}");
        }
        let sections = include_str!("../../src/components/settingsSections.ts");
        assert!(sections.contains("name: m('Advanced')") && sections.contains("name: m('Folders and tools')"));
        assert!(include_str!("../../src/motion/MotionPage.tsx").contains("t('Animation graph mode')") && include_str!("../../src/motion/MotionPage.tsx").contains("'Configured adapter'"));
    }
    /// Opening a project or a model file: one message for each kind of file the app
    /// could not read (the reader's own words stay in the details), and help that says
    /// which file to choose and where. The errors are the app's own, made from real files.
    #[test]
    fn files_the_app_cannot_open_say_which_file_and_what_to_choose() {
        use crate::app::{self as app, Application};
        let folder = tempfile::tempdir().unwrap();
        let application = Application::new(folder.path().join("state")).unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let mut newer = serde_json::to_value(deadlock_project::Project::default()).unwrap();
        newer["schema"] = 7.into();
        let cases = [
            (application.open_project(&folder.path().join("gone.dmb.json")).unwrap_err(), app::PROJECT_NOT_FOUND, "Open…", None),
            (application.open_project(&write("outfit.json", b"[1, 2]")).unwrap_err(), app::PROJECT_NOT_A_PROJECT, ".dmb.json", None),
            // A JSON object without any key of a project is not opened as an empty project.
            (application.open_project(&write("other.json", br#"{"hello": "not a project"}"#)).unwrap_err(), app::PROJECT_NOT_A_PROJECT, ".dmb.json", None),
            (application.open_project(&write("preset.json", br#"{"format": "deadlock-character-outfit", "schema": 1, "name": "Outfit"}"#)).unwrap_err(), app::PROJECT_NOT_A_PROJECT, ".dmb.json", None),
            (application.open_project(&write("newer.dmb.json", &serde_json::to_vec(&newer).unwrap())).unwrap_err(), app::PROJECT_NOT_ACCEPTED, "newer version", None),
            (application.analyze_dmx(&folder.path().join("gone.dmx")).unwrap_err(), app::MODEL_UNREADABLE, "Choose model file…", Some("project")),
            (application.analyze_dmx(&write("text.dmx", b"not a model at all")).unwrap_err(), app::DMX_UNREADABLE, "Prepare model", Some("project")),
            (application.preview_dmx(&write("broken.dmx", b"<!-- dmx encoding binary 9 format model 22 -->\n\0")).unwrap_err(), app::DMX_UNREADABLE, "Prepare model", Some("project")),
            (application.preview_source(&write("broken.glb", b"glTF\x02\0\0\0")).unwrap_err(), app::GLTF_UNREADABLE, ".glb", Some("prepare")),
        ];
        for (error, title, step, page) in cases {
            assert_eq!(error.message, title, "{error:?}");
            assert!(!error.details.is_empty(), "the reader's words stay in the details: {error:?}");
            let found = error.help.unwrap_or_else(|| panic!("no help for {title}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{title}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), page, "{title}");
        }
        // The two size and change refusals, as the app words them.
        for (title, page) in [(app::MODEL_TOO_LARGE, Some("project")), (app::MODEL_CHANGED, Some("project")), (app::PROJECT_UNREADABLE, None)] {
            let found = help("io", title, "").unwrap_or_else(|| panic!("no help for {title}"));
            assert_eq!(found.action.map(|a| a.page).as_deref(), page, "{title}");
        }
        // The controls the help names are on their pages.
        assert!(include_str!("../../src/App.tsx").contains("t('Open…')"));
        let overview = include_str!("../../src/components/ProjectOverview.tsx");
        assert!(overview.contains("t('Choose model file…')") && overview.contains("t('Choose another model…')"));
    }
    /// An empty Resource compiler, met first in Test my setup: the help says the field may be
    /// empty, names the button of both pages and does not ask for a build. The Community SDK's
    /// help names both pages' buttons too.
    #[test]
    fn help_for_an_empty_resource_compiler_fits_the_setup_test() {
        let mut settings = deadlock_project::Settings::default();
        let sdk = tempfile::tempdir().unwrap();
        settings.csdk = sdk.path().display().to_string();
        let message = deadlock_tools::toolchain::sdk_game(&settings).unwrap_err().to_string();
        let empty = help("tool", &message, "").expect("help for an empty Resource compiler");
        assert!(empty.cause.contains("is empty"), "{}", empty.cause);
        assert!(empty.steps.last().unwrap().contains("Save and check tools") && !empty.steps.iter().any(|s| s.contains("build again")), "{:?}", empty.steps);
        assert_eq!(empty.action.map(|a| a.page), Some("settings".into()));
        let sdk = help("tool", "Choose the Community SDK folder in Settings.", "").expect("Community SDK help");
        assert!(sdk.steps.iter().any(|s| s.contains("Check paths (in the new-user setup: Save and check tools)")), "{:?}", sdk.steps);
    }
    /// The model button reads Choose model file… or, once a model is chosen, Choose another model…:
    /// a step that names it names both. The Save window takes any .json name, so a step says how a
    /// project file's name usually ends, not how it must end.
    #[test]
    fn help_names_both_labels_of_the_model_button_and_no_required_project_name() {
        use crate::app::{self as app, Application};
        let folder = tempfile::tempdir().unwrap();
        let application = Application::new(folder.path().join("state")).unwrap();
        let dmx = folder.path().join("text.dmx");
        std::fs::write(&dmx, b"not a model at all").unwrap();
        let outfit = folder.path().join("outfit.json");
        std::fs::write(&outfit, b"[1, 2]").unwrap();
        let dmx_error = application.analyze_dmx(&dmx).unwrap_err();
        assert_eq!(dmx_error.message, app::DMX_UNREADABLE);
        assert!(dmx_error.help.unwrap().steps[0].contains("Choose model file… (or Choose another model…)"));
        let project_error = application.open_project(&outfit).unwrap_err();
        assert_eq!(project_error.message, app::PROJECT_NOT_A_PROJECT);
        assert!(project_error.help.unwrap().steps[0].contains("(its name usually ends in .dmb.json)"));
        for rule in RULES {
            for step in rule.steps {
                assert!(!step.contains("Choose model file…") || step.contains("Choose another model…"), "{step}");
                assert!(!step.contains("(its name ends in .dmb.json)"), "{step}");
            }
        }
    }
    /// Three help texts in plain words: whose clip the taken-clip steps mean, what the
    /// style files lack, and which two names the line of a file left under a private name gives.
    #[test]
    fn help_for_taken_clips_style_rules_and_private_names_reads_plainly() {
        use deadlock_components::{hero_clips, hero_styles};
        let taken = help("validation", hero_clips::TARGET_ADDITIVE, "").expect("taken clip help");
        assert_eq!(taken.steps, [FIND_CLIP, "Replace it with a compiled clip file instead, or use the other hero's clip in place of a different clip of this hero."]);
        let styles = help("validation", hero_styles::NO_RULE, "").expect("style rule help");
        assert!(styles.cause.contains(", and no other rule the app could place a new one after,"), "{}", styles.cause);
        let stranded = "A file could not go back to its name and stays at C:\\Game\\addons\\.dmb-check-1 (its name: C:\\Game\\addons\\pak08_dir.vpk).";
        let private = help("io", "The app's shared package could not be updated", stranded).expect("private name help");
        assert_eq!(private.steps[0], "Open the addons folder. The message gives two names: where the file is now, under a private name, and its own name, which another file has taken meanwhile.");
    }
    /// Build & install → Installed mods: a wrong Deadlock folder, an unreadable game archive,
    /// a list older than the addons folder and the Update refusals say what to do; the
    /// Update's own checks are marked as the app's own. Errors made by the real calls.
    #[test]
    fn installed_mods_messages_say_what_to_do() {
        use deadlock_pipeline::mod_update;
        let folder = tempfile::tempdir().unwrap();
        let cancel = deadlock_core::CancellationToken::new();
        let deadlock = folder.path().join("Deadlock");
        std::fs::create_dir_all(&deadlock).unwrap();
        let mut settings = deadlock_project::Settings { deadlock: deadlock.display().to_string(), ..Default::default() };
        let no_addons = mod_update::scan(&settings, &cancel).unwrap_err().to_string();
        std::fs::create_dir_all(deadlock.join("game/citadel/addons")).unwrap();
        settings.pak = deadlock.join("game/citadel/pak01_dir.vpk").display().to_string();
        let no_archive = mod_update::scan(&settings, &cancel).unwrap_err().to_string();
        let application = crate::app::Application::new(folder.path().join("state")).unwrap();
        let label = application.set_installed_mod_label("not an identity", "pak05_dir.vpk", "Main").unwrap_err();
        for (message, details, step, page) in [
            (no_addons, String::new(), "Deadlock installation", Some("settings")),
            (no_archive, String::new(), "Deadlock game archive", Some("settings")),
            (label.message.clone(), label.details.clone(), "Scan again", Some("build")),
            ("The label could not be saved".to_string(), "Access is denied. (os error 5)".to_string(), "disk is not full", None),
            ("The file is no longer in the addons folder".to_string(), r"C:\Games\Deadlock\game\citadel\addons\pak05_dir.vpk".to_string(), "Scan again", Some("build")),
            (format!("Integrity check failed: pak07_dir.vpk could not be read as a VPK (Invalid VPK header). {}", mod_update::VPK_UNREADABLE_FIX), String::new(), "Scan again", Some("build")),
            ("Integrity check failed: pak03_dir.vpk is split into several files, and Update changes only single-file VPKs. Build that mod again on Build & install and install it.".to_string(), String::new(), "Open its project", Some("build")),
            ("The project file was not found".to_string(), "The system cannot find the file specified. (os error 2)".to_string(), "Open…", None),
        ] {
            assert!(!message.contains("Integrity check failed: The game archive"), "{message}");
            let found = help("validation", &message, &details).unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), page, "{message}");
        }
        // The sentences tested by hand above are the program's own.
        let update = include_str!("../crates/deadlock-pipeline/src/mod_update.rs");
        assert!(update.contains("\"{file} could not be read as a VPK ({e}). {VPK_UNREADABLE_FIX}\""));
        assert!(update.contains("\"{file} is split into several files, and Update changes only single-file VPKs. Build that mod again on Build & install and install it.\""));
        let installed = include_str!("installed_mods.rs");
        assert!(installed.contains("AppError::io(\"The file is no longer in the addons folder\"") && installed.contains("AppError::io(\"The project file was not found\""));
        // The Update's own checks: one honest message each.
        for check in ["Only VPKs in the game's addons folder are updated here.", "Unsupported VPK filename.", "pak01_dir.vpk is the game's own archive and is never changed.", "VPK needs a parent folder.", "The rebuilt VPK lost entries; nothing was changed."] {
            assert!(update.contains(&format!("CoreError::inner(\"updating the mod\", \"{check}\")")), "{check}");
        }
        // The buttons and the field the help names.
        let page = include_str!("../../src/build/InstalledMods.tsx");
        assert!(page.contains("t('Scan again')") && page.contains("t('Open its project')"));
        assert!(include_str!("../../src/components/SettingsPage.tsx").contains("label: m('Deadlock game archive')"));
    }
    /// Extras → Sounds: a file longer than the game's sound, built without a chosen part,
    /// names the page's own button and has help that leads there. The build's real refusal.
    #[test]
    fn a_sound_longer_than_the_games_says_where_to_choose_the_part_that_plays() {
        let original = include_bytes!("../crates/deadlock-components/tests/fixtures/sound-data.bin");
        let mut long = b"RIFF".to_vec();
        long.extend((36u32 + 24).to_le_bytes());
        long.extend(b"WAVEfmt ");
        for value in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 8000u32.to_le_bytes().to_vec(), 16000u32.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
            long.extend(value);
        }
        long.extend(b"data");
        long.extend(24u32.to_le_bytes());
        long.extend([1000i16; 12].iter().flat_map(|v| v.to_le_bytes()));
        let cancel = deadlock_core::CancellationToken::new();
        let error = deadlock_components::audio::prepare_audio(original, &long, "wav", 100, "pad", &cancel).err().unwrap().to_string();
        assert!(error.contains("On Extras → Sounds, click Choose the part that plays"), "{error}");
        assert!(!error.contains("Trim longer audio"), "{error}");
        assert!(include_str!("../../src/extras/Sounds.tsx").contains("{t(\"Choose the part that plays\")}"));
        let found = help("validation", "Build failed", &error).unwrap_or_else(|| panic!("no help for {error}"));
        assert!(found.steps[0].contains("Choose the part that plays"), "{found:?}");
        assert_eq!(found.action.map(|a| a.page).as_deref(), Some("extras"));
    }
    /// Extras → Sounds: an audio file the app cannot use says why, and its help says how to
    /// export it again; a game sound an audio file cannot fill has its own help. The errors
    /// of real files, and the sentences read from their files.
    #[test]
    fn sound_files_that_cannot_be_used_say_what_to_export() {
        use deadlock_components::audio::decode_source;
        let cancel = deadlock_core::CancellationToken::new();
        let riff = |rate: u32, channels: u16| {
            let mut out = b"RIFF".to_vec();
            out.extend(36u32.to_le_bytes());
            out.extend(b"WAVEfmt ");
            out.extend(16u32.to_le_bytes());
            out.extend(1u16.to_le_bytes());
            out.extend(channels.to_le_bytes());
            out.extend(rate.to_le_bytes());
            out.extend((rate * channels as u32 * 2).to_le_bytes());
            out.extend((channels * 2).to_le_bytes());
            out.extend(16u16.to_le_bytes());
            out.extend(b"data");
            out.extend(0u32.to_le_bytes());
            out
        };
        let cases = [
            (decode_source(b"", "wav", &cancel).err().unwrap().to_string(), "The WAV is truncated or has an invalid RIFF size."),
            (decode_source(b"FORM", "aiff", &cancel).err().unwrap().to_string(), "Choose WAV, MP3, FLAC, OGG or a compatible VSND file."),
            (decode_source(b"this is not sound at all, just text", "ogg", &cancel).err().unwrap().to_string(), "The audio file could not be read as WAV, MP3, FLAC or OGG: "),
            (decode_source(&riff(44100, 2), "wav", &cancel).err().unwrap().to_string(), "This audio has no playable samples."),
        ];
        for (error, words) in cases {
            assert!(error.contains(words), "{error}");
            let found = help("validation", &error, "").unwrap_or_else(|| panic!("no help for {error}"));
            assert!(found.steps[0].contains("export it again"), "{found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("extras"), "{error}");
        }
        // The other refusals of the user's file, and the game sounds, read from their files.
        let edit = include_str!("../crates/deadlock-components/src/audio_edit.rs");
        let audio = include_str!("../crates/deadlock-components/src/audio.rs");
        for (source, sentence, step) in [
            (edit, "Choose an audio file smaller than 128 MiB.", "export it again"),
            (edit, "The audio file is empty (0 bytes).", "export it again"),
            (edit, "This file is longer than the sound editor can open: at most {EDIT_MAX_MINUTES} minutes of 48 kHz stereo audio. Choose a shorter file.", "export it again"),
            (edit, "This file contains no audio track.", "export it again"),
            (edit, "This clip exceeds the 16-million-sample editing limit. Choose a shorter clip.", "export it again"),
            (edit, "Choose mono or stereo audio between 8 kHz and 192 kHz.", "export it again"),
            (edit, "The audio changes sample rate or channels midway through.", "export it again"),
            (edit, "Audio contains invalid sample values.", "export it again"),
            (edit, "Converted audio is too large. Choose a shorter clip.", "export it again"),
            (edit, "The audio file uses a kind of audio the app cannot decode: {e}", "export it again"),
            (edit, "Could not decode the complete audio: {e}", "export it again"),
            (audio, "This procedural sound container cannot be replaced by one audio file.", "another sound"),
            (audio, "This original uses compressed audio. Import a compatible authored .vsnd_c; WAV replacement requires a PCM original.", "another sound"),
            (edit, "This legacy compressed sound has codec-specific playback settings. Use a compatible authored VSND file.", "another sound"),
        ] {
            assert!(source.contains(sentence), "not the program's sentence: {sentence}");
            let message = format!("Integrity check failed: {}", sentence.replace("{e}", "end of stream"));
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps[0].contains(step), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("extras"), "{message}");
        }
        assert!(include_str!("../../src/extras/models.ts").contains("extensions: [\"wav\", \"mp3\", \"flac\", \"ogg\", \"vsnd_c\"]"));
    }
    /// A preview read from a game archive that changed since the assets were loaded
    /// (catalogs.rs `preview_extra`, with the archive reader's own words as details).
    #[test]
    fn a_changed_game_archive_points_to_reload_assets() {
        let details = "Package input changed: C:\\Games\\Deadlock\\game\\citadel\\pak01_dir.vpk (file identity, size or timestamps)";
        let help = help("validation", "Reload character assets", details).unwrap();
        assert!(help.cause.contains("game was updated while the app was open"), "{}", help.cause);
        assert!(help.steps[0].contains("Reload assets"), "{:?}", help.steps);
        assert_eq!(help.action.map(|a| a.page).as_deref(), Some("extras"));
        assert_eq!(page("This game asset changed. Reload character assets.").as_deref(), Some("extras"));
    }
    /// A kept moving-part bone that the compiler moved past the limit for restoring the hero's own cloth.
    #[test]
    fn a_kept_bone_outside_the_cloth_restoring_limit_points_to_the_moving_parts() {
        let bone = |y: f64| deadlock_skeleton::Skeleton {
            names: vec!["root".into(), "hair_root".into()],
            parents: vec![-1, 0],
            positions: vec![[0., 0., 0.], [0., y, 0.]],
            rotations: vec![[0., 0., 0., 1.]; 2],
            scales: vec![1.; 2],
            flags: vec![0; 2],
        };
        let error = deadlock_skeleton::check_transfer(&bone(2.002), &bone(2.)).unwrap_err().to_string();
        assert_eq!(error, "The bone hair_root came out of the model compiler slightly away from where it was prepared, so the hero's own cloth cannot be put back beside it.");
        // A kept bone is named as the user's model names it.
        assert!(deadlock_skeleton::transfer_moved("dmb_secondary_hair_root").starts_with("The bone hair_root "));
        // With the reason the kept-bone repair could not run appended.
        let unrepaired = format!("{error} The kept-bone repair did not run: Generated bind reconciliation needs animation rest evidence for every model bone.");
        for message in [error.clone(), format!("Integrity check failed: {error}"), "Bind transform outside original-physics transfer budget: hair_root".into(), unrepaired] {
            let help = help("validation", &message, "").unwrap();
            assert!(help.cause.contains("hero's own cloth"), "{}", help.cause);
            assert!(help.steps[1].contains("untick the moving part that holds the bone named in the message"), "{:?}", help.steps);
            assert_eq!(help.action.map(|a| a.page).as_deref(), Some("physics"));
        }
    }
    /// More cloth points than automatic motion makes, and every chosen part set to stay
    /// still: each says what to change on Physics & preview → Moving parts.
    #[test]
    fn too_many_cloth_points_and_nothing_to_simulate_point_to_the_moving_parts() {
        // The sentences of deadlock-cloth-authoring `secondary.rs` (its own test pins the
        // count and the number of bones), read from the file.
        const SECONDARY: &str = include_str!("../crates/deadlock-cloth-authoring/src/secondary.rs");
        let sentence = "Your moving parts need {points} cloth points; the cloth of a hero takes at most 3,840. Every moving bone takes 3 points, so about {bones} to stop moving.";
        assert!(SECONDARY.contains("pub const TOO_MANY_POINTS: &str = \"Too many moving bones for the cloth\";") && SECONDARY.contains(&format!("\"{{TOO_MANY_POINTS}}\\n{sentence}\"")), "not the program's sentence");
        let nothing = "Automatic motion has nothing to simulate: every chosen moving part has the Part type Rigid — follows its bone. On the Moving parts tab of Physics & preview, give at least one part another Part type, or choose Preserve original physics on the Physics mode tab.";
        assert!(SECONDARY.contains(nothing), "not the program's sentence");
        // Too many: the title is the message's first line; the help's cause is the
        // sentence with the numbers; the button opens the Moving parts tab.
        let numbers = sentence.replace("{points}", "4,502").replace("{bones} to", "221 bones have to");
        let message = format!("Too many moving bones for the cloth\n{numbers}");
        let error = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone()));
        assert_eq!(error.message, "Too many moving bones for the cloth");
        let found = error.help.expect("help for too many cloth points");
        assert_eq!(found.cause, "Your moving parts need 4,502 cloth points; the cloth of a hero takes at most 3,840. Every moving bone takes 3 points, so about 221 bones have to stop moving.");
        assert_eq!(found.steps.len(), 4, "{found:?}");
        assert_eq!(found.steps[0], "Open Physics & preview → Moving parts.");
        assert!(found.steps[1].starts_with("Untick the parts that matter least") && found.steps[3].contains("Analyze project"), "{found:?}");
        // A part's own points are named, and the way to leave many parts out at once, by the labels of its card.
        assert!(found.steps[1].contains("takes 3 points of its own") && found.steps[1].contains("part of one bone counts as two bones"), "{found:?}");
        let groups = include_str!("../../src/preparation/PhysicsBoneChoices.tsx");
        for label in ["Untick all", "Families of groups", "Clear group selection"] {
            assert!(found.steps[2].contains(label) && groups.contains(&format!("t('{label}')")), "{label}: {found:?}");
        }
        assert_eq!(found.action, Some(HelpAction { label: "Open Moving parts".into(), page: "physics:parts".into() }));
        // Wrapped on one line, the same help with the same sentence.
        let found = help("validation", &format!("Integrity check failed: {}", message.replace('\n', ": ")), "").expect("help");
        assert!(found.cause.starts_with("Your moving parts need 4,502"), "{found:?}");
        // An empty cloth keeps its own message (the app's own check), not this help.
        let empty = crate::app::AppError::from(deadlock_core::CoreError::inner("making the automatic motion", "Secondary proxy is empty."));
        assert!(!empty.help.map(|h| h.cause).unwrap_or_default().contains("cloth points"));
        // Nothing to simulate.
        let found = help("validation", nothing, "").unwrap_or_else(|| panic!("no help for {nothing}"));
        assert!(found.steps[0].contains("Physics & preview → Moving parts") && found.steps[0].contains("Part type"), "{found:?}");
        assert_eq!(found.action.map(|a| a.page).as_deref(), Some("physics"));
        // The tab the button opens is on the page and answers the app's tab request.
        let pages_for_tab = include_str!("../../src/components/CustomizationPages.tsx");
        assert!(pages_for_tab.contains("export const PHYSICS_TAB_EVENT") && pages_for_tab.contains("'parts'"));
        // The places the messages name are on the pages.
        let pages = include_str!("../../src/components/CustomizationPages.tsx");
        assert!(pages.contains("label:t('Moving parts')") && pages.contains("label:t('Physics mode')") && pages.contains("t('Preserve original physics')"));
        let parts = include_str!("../../src/components/SecondaryMotion.tsx");
        assert!(parts.contains("[\"rigid\",m('Rigid — follows its bone')]") && parts.contains("label={t('Part type for {root}',{root})}"));
        assert!(include_str!("../../src/build/BuildPage.tsx").contains("t('Analyze project')"));
    }
    /// A joint without length inside a moving part's chain, as Analyze delivers it.
    #[test]
    fn a_joint_without_length_points_to_the_moving_parts() {
        // The sentence of deadlock-cloth-authoring `secondary::joint_without_length` (its own
        // test pins the wording), with the words every such refusal starts with.
        let message = "Integrity check failed: The moving part Hair_01 has a joint without length: the bone Hair_03 sits exactly on its parent Hair_02 and has other bones below it.";
        let help = help("validation", message, "").unwrap();
        assert!(help.cause.contains("sits exactly on the bone above it"), "{}", help.cause);
        // The way out that keeps the part moving: leave that one bone out on
        // Physics & preview, without preparing the model again.
        assert!(help.steps[0].contains("Physics & preview → Moving parts") && help.steps[0].contains("Bones") && help.steps[0].contains("untick the bone"), "{:?}", help.steps);
        assert!(help.steps[0].contains("no need to prepare the model again"), "{:?}", help.steps);
        assert!(help.steps[1].contains("Prepare model → Moving parts") && help.steps[1].contains("untick"), "{:?}", help.steps);
        assert_eq!(help.action.map(|a| a.page).as_deref(), Some("physics"));
        // Several of them in one refusal (`secondary::joints_without_length`).
        let several = "Integrity check failed: 2 bones are joints without length: each sits exactly on its parent and has other bones below it. They are Hair_03 on Hair_02 (moving part Hair_01), Tail_02 on Tail_01 (moving part Tail_01).";
        assert!(super::help("validation", several, "").unwrap().cause.contains("sits exactly on the bone above it"));
    }
    /// What automatic motion says about the chosen moving parts (the sentences of
    /// deadlock-cloth-authoring `secondary.rs`, whose own test pins the wordings):
    /// each fault has help that says what it is, on the page that settles it.
    #[test]
    fn refused_moving_parts_have_help_for_their_own_fault() {
        let again = "Open Prepare model and click Prepare model again; if this message comes back, untick";
        for (message, cause) in [
            ("Automatic secondary motion has nothing to move: no group is ticked under Detected groups on the Moving parts tab of Prepare model.".to_string(), "none is ticked"),
            ("The moving part Hair_01 is in this project's list of moving parts twice. On the Moving parts tab of Prepare model, untick it and tick it again, then click Prepare model again.".to_string(), "names one moving part twice"),
            ("The prepared model has no moving-part bones for Hair_01. If you changed the moving parts or breast motion since the model was prepared, open Prepare model and click Prepare model again; otherwise turn on Keep existing physics bones (rig only) on its Moving parts tab first.".to_string(), "has no bones for"),
            ("The prepared model has no moving-part bones for 2 chosen moving parts (Hair_01, Tail_01). If you changed the moving parts or breast motion since the model was prepared, open Prepare model and click Prepare model again; otherwise turn on Keep existing physics bones (rig only) on its Moving parts tab first.".to_string(), "has no bones for"),
            (format!("A moving part does not hang from one of the hero's bones: Hair_02 (hangs from Hair_01). A moving part must start at the body. {again} it on its Moving parts tab and prepare the model once more."), "does not fit the prepared model"),
            (format!("2 moving parts reach one of the hero's own bones: Hair_01 (reaches head), Tail_01 (reaches pelvis). The hero's bones cannot be part of a moving part. {again} them on its Moving parts tab and prepare the model once more."), "does not fit the prepared model"),
            ("No mesh is skinned to the moving part Hair_01, so automatic motion has nothing to move there. Untick it on the Moving parts tab of Prepare model, then click Prepare model again.".to_string(), "no mesh that follows them"),
            ("Breast motion is off for this project, and every moving part it keeps is a chest part, which stays still while Breast motion is off, so automatic secondary motion has nothing to move. Turn on Breast motion on the Moving parts tab of Prepare model and click Prepare model again, or choose Preserve original physics on Physics & preview.".to_string(), "every moving part this project keeps is a chest part"),
        ] {
            let help = help("validation", &format!("Integrity check failed: {message}"), "").unwrap();
            assert!(help.cause.contains(cause), "{message}: {}", help.cause);
            assert_eq!(help.action.map(|a| a.page).as_deref(), Some("prepare"), "{message}");
        }
    }
    /// The preparation review's messages for saved choices the body roles no longer
    /// allow, as the review, a refused conversion and the Blender copy deliver them.
    #[test]
    fn stale_preparation_choices_point_to_prepare_model() {
        use deadlock_preparation::{following, secondary_bones};
        let groups = secondary_bones::stale_groups_message();
        let one = following::stale_message(&["Hair_01".into()]);
        let many = following::stale_message(&(0..20).map(|i| format!("Bone_{i:02}")).collect::<Vec<_>>());
        for message in [groups.clone(), one, many.clone(), format!("Humanoid review needs attention before Blender starts:\n{many}")] {
            let help = help("validation", &message, "").unwrap();
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("prepare"), "{message}");
            // The steps name the page's current labels (deadlock-preparation page_names.rs).
            use deadlock_preparation::page_names::{JOINT_MATCHES_TAB, MOVING_PARTS_TAB, REFRESH_MATCHES, REFRESH_THE_MATCHES, USE_DETECTED_GROUPS};
            for label in [JOINT_MATCHES_TAB, MOVING_PARTS_TAB, REFRESH_MATCHES, REFRESH_THE_MATCHES, USE_DETECTED_GROUPS] {
                assert!(help.steps.iter().any(|s| s.contains(label)), "{label}: {help:?}");
            }
        }
        let blender = help("tool", "Blender preparation failed", &format!("Traceback (most recent call last):\n  File \"worker.py\", line 1\nValueError: {groups}")).unwrap();
        // Both causes are named: roles changed by the user, and a version that reads the parts differently.
        assert!(blender.cause.contains("body roles were changed") && blender.cause.contains("this version of the app reads"), "{}", blender.cause);
        assert_eq!(blender.action.unwrap().page, "prepare");
    }
    /// Every refusal of the model's own arms, as Rust gives it and (for the three
    /// the worker raises) inside a Blender failure, points to the page that fixes it.
    #[test]
    fn own_arms_refusals_point_to_the_page_that_fixes_them() {
        use deadlock_preparation::own_arms::*;
        for (message, page) in [(NEEDS_PRESERVE, "prepare"), (NEEDS_RIG, "prepare"), (EXTREME_HERO, "prepare"), (NO_CORRECTION, "prepare"),
                                (NO_POSES, "settings"), (NO_FIT_FILE, "prepare"), (OUT_OF_REACH, "prepare"), (STALE, "prepare"), (TESTED_CLOTH, "physics")] {
            let help = help("validation", message, "").unwrap_or_else(|| panic!("no help: {message}"));
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some(page), "{message}");
            // The choice is the Model fitting card: the sentences and the help name it.
            assert!((message == STALE || message.contains("Model fitting")) && !message.contains("turn the own arms off"), "{message}");
            if [NEEDS_PRESERVE, NEEDS_RIG, EXTREME_HERO, OUT_OF_REACH, TESTED_CLOTH].contains(&message) {
                assert!(message.contains("Fit & review → Proportions") && help.steps.iter().any(|s| s.contains("Model fitting")), "{message}: {help:?}");
                // The way out is the other arms choice, named as the page names it.
                assert!(message.contains("Arms fitted to the hero") && help.steps.iter().any(|s| s.contains("Arms fitted to the hero")), "{message}: {help:?}");
            }
        }
        let worker = include_str!("../crates/deadlock-preparation/resources/blender/worker.py");
        for message in [NEEDS_PRESERVE, NEEDS_RIG, EXTREME_HERO] {
            let blender = help("tool", "Blender preparation failed", &format!("Traceback (most recent call last):\n  File \"worker.py\", line 1\nValueError: {message}")).unwrap();
            assert_eq!(blender.action.unwrap().page, "prepare", "{message}");
            assert!(worker.contains(&format!("=\"{message}\"")), "worker.py must raise exactly: {message}");
        }
    }
    /// Feet on the floor with Leg joints on the hero's joints: every refusal, as Rust
    /// gives it and (for the two the worker raises in its own words) inside a Blender
    /// failure, points to the page that fixes it.
    #[test]
    fn feet_on_the_floor_with_legs_on_the_hero_joints_has_help() {
        use deadlock_preparation::fitting::*;
        use deadlock_preparation::own_arms::{TESTED_CLOTH_ANKLES, STALE};
        for (message, page) in [(LEG_FLOOR_REFUSED, "prepare"), (SHINS_NEEDS_JOINTS, "prepare"), (SHINS_NEEDS_RIG, "prepare"), (SHINS_NO_CORRECTION, "prepare"),
                                (SHINS_NO_FIT_FILE, "prepare"), (TESTED_CLOTH_ANKLES, "physics"), (STALE, "prepare")] {
            let help = help("validation", message, "").unwrap_or_else(|| panic!("no help: {message}"));
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some(page), "{message}");
            assert!(message == STALE || (message.contains("Model fitting") && message.contains("Feet on the floor")), "{message}");
        }
        let retarget = include_str!("../crates/deadlock-preparation/resources/blender/retarget.py");
        for (piece, text) in [("'be used with a Leg joints choice that puts the legs on the hero\\'s joints: they would take them '", "Feet on the floor -> Shorten or lengthen the legs and Move the whole character up or down cannot be used with a Leg joints choice that puts the legs on the hero's joints: they would take them off the joints again. Choose Line up the ankles or Shorten the shins."),
                              ("SHINS_NEEDS_JOINTS = ('Feet on the floor -> Shorten the shins works only with Preserve source proportions and a Leg joints '", "Feet on the floor -> Shorten the shins works only with Preserve source proportions and a Leg joints choice that puts the legs on the hero's joints. Choose another Feet on the floor option.")] {
            // The worker's sentence as Python joins it (retarget.py holds it in pieces).
            assert!(retarget.contains(piece), "retarget.py no longer says: {piece}");
            let blender = help("tool", "Blender preparation failed", &format!("Traceback (most recent call last):\n  File \"worker.py\", line 1\nValueError: {text}")).unwrap();
            assert_eq!(blender.action.unwrap().page, "prepare", "{text}");
        }
    }
    /// Analyze's refusal of switched-off separate parts of the user's model with a tested cloth setup.
    #[test]
    fn switched_off_parts_with_tested_cloth_point_to_mesh_mapping() {
        let message = deadlock_pipeline::own_parts::TESTED_CLOTH;
        let help = help("validation", message, &format!("Integrity check failed: {message}")).expect("help");
        assert!(help.cause.contains("separate parts of your model"), "{}", help.cause);
        assert_eq!(help.action.map(|a| a.page).as_deref(), Some("mapping"));
    }
    /// The build's refusal when the separate parts were switched after Analyze.
    #[test]
    fn separate_parts_switched_after_analysis_ask_for_analyze() {
        let message = deadlock_pipeline::own_parts::CHANGED_AFTER_ANALYSIS;
        let help = help("validation", message, &format!("Integrity check failed: {message}")).expect("help");
        assert!(help.cause.contains("switched on or off on Mesh mapping after the project was analyzed"), "{}", help.cause);
        assert_eq!(help.steps, ["Click Analyze project again.", "Build again."]);
        assert_eq!(help.action.map(|a| a.page).as_deref(), Some("mapping"));
    }
    /// A prepared model that no longer fits its gun file or the project's choices
    /// (deadlock-preparation service.rs and provenance.rs, and weapon_fit.py inside a
    /// Blender failure): each message has help on Prepare model.
    #[test]
    fn a_prepared_model_that_is_out_of_date_points_to_prepare_model() {
        let gun = "The gun file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.";
        assert!(include_str!("../crates/deadlock-preparation/src/provenance.rs").contains(gun), "provenance.rs gives another sentence");
        let named = gun.replace("checked.", r"checked: C:\files\gun.fbx.");
        assert!(include_str!("../crates/deadlock-preparation/src/provenance.rs").contains(&gun.replace("checked.", "checked: {}.")), "provenance.rs names the gun file otherwise");
        for message in [deadlock_preparation::service::MOVING_PARTS_CHANGED, gun, &named] {
            let help = help("validation", message, &format!("Integrity check failed: {message}")).unwrap_or_else(|| panic!("no help: {message}"));
            assert_eq!(help.action.map(|a| a.page).as_deref(), Some("prepare"), "{message}");
        }
        // The script holds its sentence in two pieces, with its own quoting.
        let script = include_str!("../crates/deadlock-preparation/resources/blender/weapon_fit.py");
        assert!(script.contains(r#"'Joining the gun\'s parts changed their geometry. On the Gun tab of Prepare model, turn off '"#), "weapon_fit.py raises another sentence");
        assert!(script.contains(r#"'"Join each gun\'s parts into one mesh" and prepare the model again.'"#), "weapon_fit.py raises another sentence");
        let joined = "Joining the gun's parts changed their geometry. On the Gun tab of Prepare model, turn off \"Join each gun's parts into one mesh\" and prepare the model again.";
        let blender = help("tool", "Blender preparation failed", &format!("Traceback (most recent call last):\n  File \"weapon_fit.py\", line 1\nValueError: {joined}")).unwrap();
        assert!(blender.cause.contains("joins each gun's parts"), "{}", blender.cause);
        assert_eq!(blender.action.unwrap().page, "prepare");
        // The switch as the Gun tab names it.
        assert!(include_str!("../../src/preparation/WeaponPanel.tsx").contains("Join each gun's parts into one mesh"));
    }
    /// Prepare model's refusals when what the check knows no longer fits the files, the hero
    /// or this version of the app: each says which button to click again, in one sentence.
    #[test]
    fn prepare_model_refusals_say_which_step_to_take_again() {
        use deadlock_preparation::{provenance, service};
        let check = "Load and check only";
        for (message, step) in [
            (provenance::PROPS_OR_EXPRESSION_CHANGED.to_string(), check),
            (provenance::PROPS_UNPROVED.to_string(), check),
            (format!("{}2). {}", provenance::PROP_REPLACED, provenance::CHECK_AGAIN), check),
            (format!("{}. {}", provenance::GARMENT_REPLACED, provenance::CHECK_AGAIN), check),
            (format!("{}: C:\\models\\textures\\Face.png (a file of the added garment). {}", provenance::SOURCE_FILE_CHANGED, provenance::CHECK_AGAIN), check),
            (service::HERO_CHANGED.to_string(), check),
            (service::OLDER_PREPARATION.to_string(), "Prepare model again"),
            (service::PREPARED_CHANGED.to_string(), "Prepare model again"),
            (service::PREPARED_MISSING.to_string(), "Prepare model again"),
            (service::RECORD_MISSING.to_string(), check),
            (service::RECORD_DAMAGED.to_string(), check),
            (service::CHECK_MISSING.to_string(), check),
        ] {
            assert!(message.contains(step), "the message says what to click: {message}");
            for text in [message.clone(), format!("Integrity check failed: {message}")] {
                let found = help("validation", &text, "").unwrap_or_else(|| panic!("no help for {text}"));
                assert!(found.steps.iter().any(|s| s.contains(step)), "{text}: {found:?}");
                assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"), "{text}");
            }
        }
        // Refusals whose own words name no button: the help does.
        for (source, message, step) in [
            (include_str!("../crates/deadlock-preparation/src/service.rs"), "Prepare this humanoid and accept its review before Analyze / Build.", check),
            (include_str!("../crates/deadlock-preparation/src/provenance.rs"), "Clothing selection changed. Import and prepare the garment again.", check),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Choose a supported Arm skinning option in Fit & review.", "Fit & review"),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Model fitting: choose a supported Leg joints option.", "Fit & review"),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Model fitting: Turn the feet toward the hero's must be enabled or disabled.", "Fit & review"),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Model fitting: the own-arms choice must be on or off.", "Fit & review"),
            (include_str!("../crates/deadlock-preparation/src/fitting.rs"), "Model fitting: Character size must be a whole number from 80 to 125 percent.", "Fit & review"),
        ] {
            assert!(source.contains(message), "not the program's sentence: {message}");
            let found = help("validation", message, &format!("Integrity check failed: {message}")).unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps[0].contains(step), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"), "{message}");
        }
        // The old wordings are gone from the program.
        let sources = [include_str!("../crates/deadlock-preparation/src/provenance.rs"), include_str!("../crates/deadlock-preparation/src/service.rs")];
        for old in ["import and prepare again", "Import and prepare again", "Revalidate preparation", "Target hero changed", "Changed or missing source input", "no source proof"] {
            assert!(sources.iter().all(|s| !s.contains(old)), "still says {old}");
        }
        assert!(sources[0].contains("format!(\"{SOURCE_FILE_CHANGED}: {} (a file of the added garment). {CHECK_AGAIN}\", path.display())"));
        // The place and the button the messages name.
        assert_eq!(deadlock_preparation::page_names::LOAD_AND_CHECK, check);
        assert!(include_str!("../../src/preparation/pageNames.ts").contains("loadAndCheck:m('Load and check only')"));
        assert!(include_str!("../../src/preparation/panels/PrepTopBar.tsx").contains("Model file & orientation"));
    }
    /// Shape keys and the expression: the review's issues (alone and in a refused conversion), the
    /// attached-prop refusals, and the scripts' sentences inside a Blender failure, with the
    /// scripts' sentences taken from static_face.py and worker.py so rewording one breaks this test.
    #[test]
    fn shape_key_and_expression_messages_point_to_the_shape_keys_group() {
        use deadlock_preparation::{provenance, service};
        let blender = |message: &str| help("tool", "External tool failed", &format!("Tool C:\\Program Files\\Blender Foundation\\Blender 5.2\\blender.exe failed (exit code 23).\nstderr:\nTraceback (most recent call last):\n  File \"static_face.py\", line 1\nValueError: {message}")).unwrap_or_else(|| panic!("no help: {message}"));
        let expect = |found: Help, cause: &str, message: &str| {
            assert!(found.cause.contains(cause), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"), "{message}");
        };
        // The review, as Check for problems shows it and as a refused conversion gives it.
        for message in [service::shape_key_choice_needed(3), service::shape_key_choice_unsupported()] {
            expect(help("validation", &message, "").unwrap(), "needs to know which one", &message);
            let refused = format!("Humanoid review needs attention before Blender starts:\n{message}");
            expect(help("validation", &refused, "").unwrap(), "needs to know which one", &refused);
        }
        let found = help("validation", &service::shape_key_choice_needed(3), "").unwrap();
        assert!(found.steps[1].contains("Choose an expression (static)"), "{found:?}");
        // The attached props and the expression.
        expect(help("validation", provenance::PROPS_CHANGED, "").unwrap(), "part of the checked model", provenance::PROPS_CHANGED);
        expect(help("validation", provenance::MODEL_FILE_NOT_CHECKED, "").unwrap(), "must be checked again before it is prepared", provenance::MODEL_FILE_NOT_CHECKED);
        expect(help("validation", provenance::PROPS_OR_EXPRESSION_CHANGED, "").unwrap(), "does not have them yet", provenance::PROPS_OR_EXPRESSION_CHANGED);
        // The scripts' sentences.
        let face = include_str!("../crates/deadlock-preparation/resources/blender/static_face.py");
        let worker = include_str!("../crates/deadlock-preparation/resources/blender/worker.py");
        let quoted = |script: &str, start: &str| -> String {
            let at = script.find(&format!("Refused('{start}")).unwrap_or_else(|| panic!("no Refused('{start}"));
            script[at + "Refused('".len()..].split('\'').next().unwrap().to_string()
        };
        let way_out = face.lines().find_map(|l| l.strip_prefix("WAY_OUT='")).and_then(|l| l.strip_suffix('\'')).expect("WAY_OUT in static_face.py");
        for message in [quoted(face, "This model has shape keys."), quoted(worker, "This model has shape keys and no choice")] {
            expect(blender(&message), "needs to know which one", &message);
            expect(help("validation", &message, "").unwrap(), "needs to know which one", &message);
        }
        for (piece, message) in [
            ("'The shape key '+name+' is masked by a vertex group, so an expression cannot be baked from it. '+WAY_OUT", format!("The shape key Face/Smile is masked by a vertex group, so an expression cannot be baked from it. {way_out}")),
            ("'The shape keys of '+obj.name+' are driven or animated, so an expression cannot be baked from them. '+WAY_OUT", format!("The shape keys of Face are driven or animated, so an expression cannot be baked from them. {way_out}")),
            ("'The shape keys of '+obj.name+' are absolute keys, so an expression cannot be baked from them. '+WAY_OUT", format!("The shape keys of Face are absolute keys, so an expression cannot be baked from them. {way_out}")),
        ] {
            assert!(face.contains(piece), "static_face.py raises another sentence than {piece}");
            let found = blender(&message);
            assert!(found.steps[0].contains("Keep the saved shape (static)"), "{found:?}");
            expect(found, "cannot be baked from", &message);
        }
        let missing = "The expression uses shape keys this model does not have: Face/Smile. On Prepare model, open the Shape keys tab, remove the shape keys the model does not have, then click Prepare model again.";
        assert!(face.contains("'The expression uses shape keys this model does not have: '+', '.join(sorted(missing))+'. On Prepare model, open the Shape keys tab, remove the shape keys the model does not have, then click Prepare model again.'"), "static_face.py raises another sentence");
        let found = blender(missing);
        assert!(found.steps[0].contains("Remove them"), "{found:?}");
        expect(found, "does not have", missing);
        // The button and the switch the help names, as the Shape keys tab and Appearance & weapons → Face draw them.
        let shapes = include_str!("../../src/preparation/panels/ShapeKeysPanel.tsx");
        assert!(shapes.contains("t('Remove them')"));
        // "above the sliders": the line with Remove them comes before the list of sliders.
        assert!(shapes.find("t('Remove them')").unwrap() < shapes.find("className=\"sk-list\"").unwrap());
        for step in RULES.iter().flat_map(|rule| rule.steps.iter()) { assert!(!step.contains("Fit & review → Shape keys"), "{step}"); }
        assert!(include_str!("../../src/components/MaterialEditor.tsx").contains("t('Bake a static expression into the model')"));
        assert!(include_str!("../../src/components/Appearance.tsx").contains("label: t('Face')"));
    }
    #[test]
    fn blink_from_a_shape_key_messages_point_to_face_in_the_game() {
        let lids = include_str!("../crates/deadlock-preparation/resources/blender/made_lids.py");
        let line = |start: &str| lids.lines().find_map(|l| l.strip_prefix(start)).and_then(|l| l.strip_suffix('\x27')).unwrap_or_else(|| panic!("{start}")).to_string();
        let cannot = line("CANNOT='");
        let way_out = format!("{}{}", line("WAY_OUT=('"), lids.lines().find_map(|l| l.trim().strip_prefix("' or switch the blink off")).map(|rest| format!(" or switch the blink off{}", rest.trim_end_matches(")").trim_end_matches('\x27'))).unwrap());
        for (piece, end) in [
            ("': your model has no such shape key.'+way_out", ": your model has no such shape key."),
            ("': its mesh is not part of the converted model.'+made_lids.WAY_OUT", ": its mesh is not part of the converted model."),
            ("': the hero has no upper eyelid bones of its own.'+WAY_OUT", ": the hero has no upper eyelid bones of its own."),
        ] {
            let worker = include_str!("../crates/deadlock-preparation/resources/blender/worker.py");
            assert!(lids.contains(piece) || worker.contains(piece), "made_lids.py raises another sentence than {piece}");
            let message = format!("{cannot}Face/Blink{end}{way_out}");
            let found = help("tool", "External tool failed", &format!("Tool C:\\Program Files\\Blender Foundation\\Blender 5.2\\blender.exe failed (exit code 23).\nstderr:\nTraceback (most recent call last):\n  File \"made_lids.py\", line 1\nValueError: {message}")).unwrap_or_else(|| panic!("no help: {message}"));
            assert!(found.cause.contains("cannot make it"), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"), "{message}");
        }
        assert!(include_str!("../../src/preparation/panels/FacePanel.tsx").contains("t('Blink from your model’s shape key')"));
    }
    #[test]
    fn mouth_from_a_shape_key_messages_point_to_face_in_the_game() {
        let mouth = include_str!("../crates/deadlock-preparation/resources/blender/made_mouth.py");
        let lids = include_str!("../crates/deadlock-preparation/resources/blender/made_lids.py");
        let worker = include_str!("../crates/deadlock-preparation/resources/blender/worker.py");
        let line = |start: &str| mouth.lines().find_map(|l| l.strip_prefix(start)).and_then(|l| l.strip_suffix('\'')).unwrap_or_else(|| panic!("{start}")).to_string();
        let cannot = line("CANNOT='");
        let way_out = format!("{}{}", line("WAY_OUT=('"), mouth.lines().find_map(|l| l.trim().strip_prefix("' or choose None there")).map(|rest| format!(" or choose None there{}", rest.trim_end_matches(")").trim_end_matches('\''))).unwrap());
        for (piece, end) in [
            ("': your model has no such shape key.'+way_out", ": your model has no such shape key."),
            ("': its mesh is not part of the converted model.'+made_mouth.WAY_OUT", ": its mesh is not part of the converted model."),
            ("': the hero has no jaw bone of its own.'+WAY_OUT", ": the hero has no jaw bone of its own."),
            ("' when the jaw turns down).'+WAY_OUT", ": it does not open the mouth (no point it moves comes nearer when the jaw turns down)."),
        ] {
            assert!(mouth.contains(piece) || lids.contains(piece) || worker.contains(piece), "made_mouth.py raises another sentence than {piece}");
            let message = format!("{cannot}Face/Open{end}{way_out}");
            let found = help("tool", "External tool failed", &format!("Tool C:\\Program Files\\Blender Foundation\\Blender 5.2\\blender.exe failed (exit code 23).\nstderr:\nTraceback (most recent call last):\n  File \"made_mouth.py\", line 1\nValueError: {message}")).unwrap_or_else(|| panic!("no help: {message}"));
            assert!(found.cause.contains("opening mouth") && found.cause.contains("cannot make it"), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"), "{message}");
        }
        assert!(include_str!("../../src/preparation/panels/FacePanel.tsx").contains("t('Mouth from your model’s shape key')"));
    }
    /// A build or Analyze refused because the angle changed after the weights were made from a shape key.
    #[test]
    fn a_changed_shape_key_angle_points_to_prepare_model() {
        for kind in ["integrity", "validation"] {
            let message = format!("Integrity check failed: {}", deadlock_preparation::service::SHAPE_AMOUNT_CHANGED);
            let found = help(kind, &message, "").unwrap_or_else(|| panic!("no help: {message}"));
            assert!(found.cause.contains("made for one angle"), "{found:?}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some("prepare"));
        }
    }
    /// The refusals about the hero's own pieces kept beside the replacement, as the
    /// build gives them, point to Mesh mapping, where their Keep switches are.
    #[test]
    fn kept_hero_piece_refusals_point_to_mesh_mapping() {
        use deadlock_pipeline::built_in::{check_kept, CompiledMesh, KeptMesh};
        use std::collections::{BTreeMap, BTreeSet};
        let kept = KeptMesh {
            name: "body_kept".into(),
            beside: "body".into(),
            file: "models/heroes/sample/dmx/body_kept.dmx".into(),
            pieces: vec!["sample_gun:weapon".into()],
            triangles: BTreeMap::from([("models/heroes/sample/materials/sample_gun.vmat".to_owned(), 12)]),
            bones: BTreeSet::from(["weapon".to_owned()]),
            bytes: vec![],
        };
        let missing = check_kept(&BTreeMap::new(), std::slice::from_ref(&kept)).unwrap_err().to_string();
        let drawn = CompiledMesh { triangles: BTreeMap::from([("models/heroes/sample/materials/sample_gun.vmat".to_owned(), 10)]), bones: BTreeSet::from(["weapon".to_owned()]) };
        let changed = check_kept(&BTreeMap::from([("body_kept".to_owned(), drawn)]), std::slice::from_ref(&kept)).unwrap_err().to_string();
        let unbound = CompiledMesh { triangles: BTreeMap::from([("models/heroes/sample/materials/sample_gun.vmat".to_owned(), 12)]), bones: BTreeSet::new() };
        let unbound = check_kept(&BTreeMap::from([("body_kept".to_owned(), unbound)]), std::slice::from_ref(&kept)).unwrap_err().to_string();
        assert!(missing.contains(deadlock_pipeline::built_in::KEPT_MISSING) && changed.contains(deadlock_pipeline::built_in::KEPT_CHANGED) && unbound.contains("is not bound to the bone weapon"), "{missing} / {changed} / {unbound}");
        let named = "Integrity check failed: The hero already has a render node named body_kept, so its own pieces cannot be kept beside body.";
        // Only the check of the compiled model belongs to the build; the others can stop
        // any step that reads the project, so their help names no step.
        for (message, of_the_build) in [(missing, true), (changed, true), (unbound, true), (named.to_owned(), false), ("Kept pieces: body_kept was not written".to_owned(), false)] {
            let help = help("validation", &message, "").unwrap_or_else(|| panic!("no help: {message}"));
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("mapping"), "{message}");
            assert!(help.steps.iter().any(|s| s.contains("Mesh mapping") && s.contains("Keep")), "{help:?}");
            assert_eq!(help.cause.contains("the build stopped"), of_the_build, "{message}: {}", help.cause);
        }
    }
    /// A saved match that makes a parallel leg joint follow another joint, as the
    /// review gives it and as the Blender conversion refuses it.
    #[test]
    fn parallel_leg_joints_with_old_matches_point_to_checking_the_model_again() {
        let review = "Humanoid review needs attention before Blender starts:\n足D.L is a parallel leg joint of 足.L; re-detect body mapping so both skin chains use the same leg joint.";
        let blender = "Traceback (most recent call last):\n  File \"retarget.py\", line 1\nValueError: Parallel leg joint 足D.L must use the same joint as 足.L. Re-detect body mapping before preparation.";
        for (kind, message, details) in [("validation", review, ""), ("tool", "Blender preparation failed", blender)] {
            let help = help(kind, message, details).unwrap();
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("prepare"), "{message}");
            assert!(help.steps.iter().any(|s| s.contains(deadlock_preparation::page_names::LOAD_AND_CHECK)), "{help:?}");
        }
    }
    /// Twins of the arm bones that a saved match keeps on another joint, as the
    /// review gives it and as the Blender conversion refuses it.
    #[test]
    fn arm_twins_on_another_joint_point_to_refreshing_the_matches() {
        let rows = [("part_a.L".to_owned(), "clavicle_L".to_owned()), ("part_b.L".to_owned(), "clavicle_L".to_owned())];
        let review = format!("Humanoid review needs attention before Blender starts:\n{}", deadlock_preparation::leg_chains::arm_twins_message(&rows));
        let blender = "Traceback (most recent call last):\n  File \"retarget.py\", line 1\nValueError: These bones carry the skin of the arms but follow another joint: part_a.L. On the Joint matches tab, press Refresh suggestions using my roles so they follow the arms.";
        for (kind, message, details) in [("validation", review.as_str(), ""), ("tool", "Blender preparation failed", blender)] {
            let help = help(kind, message, details).unwrap();
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("prepare"), "{message}");
            assert!(help.cause.contains("skin of its arms"), "{help:?}");
            assert!(help.steps.iter().any(|s| s.contains("Refresh the matches")), "{help:?}");
        }
    }
    /// The kept moving parts as a whole: too many bones, or two groups that share
    /// bones, as the review, a refused conversion and the Blender copy deliver
    /// them; and the earlier sentence that older reports and logs may hold.
    #[test]
    fn kept_bone_limit_and_shared_bones_point_to_the_moving_parts_tab() {
        use deadlock_preparation::{page_names::{LOAD_AND_CHECK, MOVING_PARTS_TAB, USE_DETECTED_GROUPS}, secondary_bones::{self, PhysicsGroup, MAX_KEPT_BONES}};
        let group = |root: &str, count: usize| PhysicsGroup { root: root.into(), source_anchor: "head".into(), target_anchor: "head".into(),
            source_bones: (0..count).map(|i| format!("{root}_{i:03}")).collect(), weighted_bones: vec![] };
        let groups = [group("hair_a", MAX_KEPT_BONES / 2), group("tail_a", MAX_KEPT_BONES + 1 - MAX_KEPT_BONES / 2)];
        let too_many = secondary_bones::too_many_bones_message(MAX_KEPT_BONES + 1, &groups);
        assert_eq!(secondary_bones::kept_bones_problem(&groups).as_deref(), Some(too_many.as_str()));
        let shared = secondary_bones::shared_bones_message("hair_a", "hair_b");
        let earlier = format!("Selected physics branches overlap or exceed {MAX_KEPT_BONES} bones.");
        for (message, cause) in [(too_many.clone(), "more bones in total"), (earlier, "more bones in total"), (shared.clone(), "contain the same bones")] {
            for (kind, text, details) in [("validation", message.clone(), String::new()),
                ("validation", format!("Humanoid review needs attention before Blender starts:\nMoving parts: {message}"), String::new()),
                ("tool", "Blender preparation failed".to_string(), format!("Traceback (most recent call last):\n  File \"worker.py\", line 1\nValueError: {message}"))] {
                let help = help(kind, &text, &details).unwrap();
                assert!(help.cause.contains(cause), "{text}: {help:?}");
                assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("prepare"), "{text}");
                assert!(help.steps.iter().any(|s| s.contains(MOVING_PARTS_TAB)), "{help:?}");
            }
        }
        assert!(help("validation", &shared, "").unwrap().steps.iter().any(|s| s.contains(USE_DETECTED_GROUPS) && s.contains(LOAD_AND_CHECK)));
        // The page's count line is what the first step tells the user to read.
        assert!(help("validation", &too_many, "").unwrap().steps[0].contains("kept bones count"));
    }
    /// More kept groups than automatic motion moves, as the review and Analyze
    /// deliver it: its own rule, not the kept-bones one.
    #[test]
    fn kept_group_limit_points_to_the_families_on_the_moving_parts_tab() {
        use deadlock_preparation::{page_names::MOVING_PARTS_TAB, secondary_bones::{self, MAX_KEPT_GROUPS}};
        let roots: Vec<String> = (0..=MAX_KEPT_GROUPS).map(|i| format!("sleeve_L_{i:03}")).collect();
        let message = secondary_bones::too_many_groups_message(roots.iter().map(|r| (r.as_str(), "arm_lower_L")));
        assert!(message.contains(&format!("sleeve_L on arm_lower_L ({})", MAX_KEPT_GROUPS + 1)), "{message}");
        for (kind, text) in [("validation", message.clone()),
            ("validation", format!("Humanoid review needs attention before Blender starts:\nMoving parts: {message}"))] {
            let help = help(kind, &text, "").unwrap();
            assert!(help.cause.contains("moving-part groups"), "{text}: {help:?}");
            assert!(!help.cause.contains("more bones in total"), "{help:?}");
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("prepare"));
            assert!(help.steps.iter().any(|s| s.contains(MOVING_PARTS_TAB) && s.contains("kept groups count")), "{help:?}");
            assert!(help.steps.iter().any(|s| s.contains("Families of groups") && s.contains("Untick all")), "{help:?}");
        }
        // The labels the steps name are the page's own (Moving parts tab).
        let page = include_str!("../../src/preparation/PhysicsBoneChoices.tsx");
        for label in ["t('Families of groups')", "t('Untick all')", "t('Kept groups: {count} of {limit}'"] {
            assert!(page.contains(label), "PhysicsBoneChoices.tsx no longer has {label}");
        }
    }
    /// Messages copied from real failure logs.
    #[test]
    fn real_failures_point_to_the_page_that_fixes_them() {
        for (message, expected) in [
            ("The reference presets are not included in this build. Choose Automatic for the movement.", "physics"),
            ("The reference presets require the Haze conversion. Use Automatic for another hero.", "physics"),
            ("Build failed: Cannot prepare texture models/heroes_wip/x/textures/builder/2a09f359f07fc774.png: Format error decoding Png: Invalid PNG signature.", "appearance"),
            // The fix is choosing Reduced CSDK 13, in Settings.
            ("Compiler startup schema mismatch (ParticleFloatType_t). This happens before VMDL loading", "settings"),
            (r"Model compiler is missing: \\?\C:\Deadlockmoddingtools\Reduced_CSDK_12\game\bin_cs2\win64\resourcecompiler.exe.", "settings"),
            (r"The Community SDK is incomplete: \\?\C:\Deadlockmoddingtools\Reduced_CSDK_12\game\citadel\gameinfo.gi is missing.", "settings"),
            // Reduced CSDK 13: toolchain::MODEL_TOOLSET_NOT_SET and sdk_game's messages.
            (deadlock_tools::toolchain::MODEL_TOOLSET_NOT_SET, "settings"),
            ("The model compiler is not set up. Choose Reduced CSDK 13 as the Community SDK in Settings: it compiles the hero model too, so nothing else needs installing.", "settings"),
            ("The model compiler is not set up. Reduced CSDK 12 cannot compile hero models; Reduced CSDK 13 replaces it and compiles materials and the hero model, so choose it as the Community SDK. An already downloaded model toolset can still be chosen under Settings → Advanced → Downloaded model toolset (older setups).", "settings"),
            (r"Select the material compiler in Settings → Resource compiler: \\?\C:\Tools\Reduced_CSDK_13\Reduced_CSDK_13\game\bin\win64\resourcecompiler.exe.", "settings"),
            (r"Settings → Community SDK points to the folder around the SDK. Choose \\?\C:\Tools\Reduced_CSDK_13\Reduced_CSDK_13 instead (the SDK was extracted inside a folder of the same name).", "settings"),
            ("Choose DepotDownloader.exe. Download DepotDownloader-windows-x64.zip", "setup"),
            (r"Nothing has been downloaded into C:\Tools\DMBTools yet.", "setup"),
            (r"Copy staged archive: There is not enough space on the disk. (os error 112)", "settings"),
            (r"This project's output folder already holds C:\w\output\pak18_dir.vpk, and the build was not allowed to replace it. Click Build mod on Build & install again: it replaces the project's own output.", "build"),
            ("Prepared secondary group is missing: Bone_Breast_L_00. Prepare with Keep existing physics bones.", "prepare"),
            // Issue #5: secondary.rs PRESERVE_OFF and NO_MOVING_PART_BONES.
            ("Automatic secondary motion moves the hair, cloth and tail bones kept from your model's rig, but Keep existing physics bones is off. On Prepare model, turn it on (Moving parts tab), click Prepare model again, then click Analyze project again.", "prepare"),
            ("The model in use has no moving-part bones kept from your rig, so automatic secondary motion has nothing to move. If you turned on Keep existing physics bones after the model was prepared, open Prepare model and click Prepare model again, then click Analyze project again. Clothes weighted only to body bones have no bones of their own to move.", "prepare"),
            ("Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.", "prepare"),
            ("The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building.", "prepare"),
            (deadlock_preparation::service::GUN_PLACEMENT_CHANGED, "prepare"),
            (deadlock_preparation::service::GUN_CHOICES_CHANGED, "prepare"),
            (deadlock_preparation::choices::MODEL_FILE_CHANGED, "prepare"),
            (deadlock_preparation::choices::ORIENTATION_CHANGED, "prepare"),
            (deadlock_preparation::choices::SCENE_CHANGED, "prepare"),
            (deadlock_preparation::choices::SHAPE_KEYS_CHANGED, "prepare"),
            (deadlock_preparation::choices::FACE_CHANGED, "prepare"),
            (deadlock_preparation::choices::MOTION_CHANGED, "prepare"),
            (deadlock_preparation::choices::MATCHES_CHANGED, "prepare"),
            (deadlock_preparation::choices::LANDMARKS_CHANGED, "prepare"),
            (deadlock_preparation::choices::FIT_DETAILS_CHANGED, "prepare"),
            ("The prepared model does not match the Model fitting choice of this project. Open Prepare model and click Prepare model again.", "prepare"),
            // Issue #6, with the detail the audit now gives.
            ("Invalid compiled mesh remapping table: mesh 1 (Face) refers to bone 5 but the compiled skeleton has 3 bones (2 such entries in 1 meshes)", "build"),
            // Analyze on a model with a crossing face (a gun mesh, before folded faces were accepted).
            ("Integrity check failed: Preview cannot triangulate a self-intersecting polygon", "prepare"),
            ("Integrity check failed: Preview cannot triangulate this DMX polygon; check for self-intersections", "prepare"),
            // Skirt panels the compiler would merge, after compiling and (with the new check) at Analyze.
            ("Cloth validation: Missing or ambiguous generated bone: dmb_secondary_侧裙_0_0", "prepare"),
            ("Bones 侧裙_0_0 and 前裙_0_0 would get the same name in the compiled model: the model compiler writes every character other than A–Z, 0–9 and _ as _, so both become _______0_0. Open Prepare model and click Prepare model again so the app gives them distinct names, or rename one of them in Blender.", "prepare"),
            // A prepared model after a game update changed the hero.
            ("Skeleton reference belongs to different original model", "prepare"),
            ("Extended skeleton missing original identities", "prepare"),
            ("Cloth validation: Native secondary fitting is incomplete: dmb_secondary_HB_0_0", "physics"),
            ("Native float32 precision collapses or reverses a cloth proxy face", "physics"),
            (r"C:\Downloads: The system cannot find the file specified. (os error 2)", "settings"),
            (r"\\?\C:: Incorrect function. (os error 1)", "settings"),
            // Issue #7 (Russian Windows), then the staging check that replaced it.
            (r"Operation could not be completed: Publish E:\workspace\0123456789abcdef0123456789abcdef\humanoid_preparation\fedcba9876543210fedcba9876543210\source\Programs\#фон #небо #город #море #лес #поле #река #гора #сад #дом #мост #парк #луна #снег #да #wallpaper #sky #city #sea #forest #field #river #hill #garden #house #bridge #park #moon #snow #example #long #file .jpg: Системе не удается найти указанный путь. (os error 3)", "settings"),
            // The staging checks that remain now that long textures get shorter copies (source.rs).
            (r"D:\Models\Hero\textures\#фон #небо #город.jpg is too long for Blender once copied into the workspace, even under a short name: its path there would be 271 characters, and Blender can only open paths shorter than 260. Choose a shorter Workspace folder in Settings, for example C:\DMB.", "settings"),
            (r"The model file D:\Models\Hero\hero.fbx is too long for Blender once copied into the workspace: its path there would be 261 characters, and Blender can only open paths shorter than 260. Choose a shorter Workspace folder in Settings, for example C:\DMB, or give the model file a shorter name.", "settings"),
            (r"D:\Models\Hero\data\hero.bin is too long for Blender once copied into the workspace: its path there would be 289 characters, and Blender can only open paths shorter than 260. Blender reads this glTF data file from exactly that path, so choose a shorter Workspace folder in Settings, for example C:\DMB, or export the model again with shorter folder and file names.", "settings"),
            (r"Operation could not be completed: Publish C:\w\source\Textures\body.png: The filename or extension is too long. (os error 206)", "settings"),
            // FBX staging's two folder limits, in source.rs's words.
            ("FBX texture folder too large. Export this character into a dedicated folder.", "project"),
            (r"The folder of the model, C:\Users\me\Downloads, holds too many files to search for its textures (more than 200000). Put the model and its textures in a folder of their own.", "project"),
            ("Load error: Failed to load document kv3 data: No valid format conversion from 'dmb_modeldoc_probe' to 'modeldoc41'", "setup"),
        ] {
            assert_eq!(page(message).as_deref(), Some(expected), "{message}");
        }
        // The staging message gets its own help, not the compiler path help.
        let blender_path = help("validation", r"The model file D:\m\hero.fbx is too long for Blender once copied into the workspace: its path there would be 261 characters, and Blender can only open paths shorter than 260. Choose a shorter Workspace folder in Settings, for example C:\DMB, or give the model file a shorter name.", "").unwrap();
        assert!(blender_path.cause.contains("too long for Blender") && blender_path.steps[1].contains("Workspace folder"), "{blender_path:?}");
        assert!(blender_path.steps[0].contains("model file") && !blender_path.steps.iter().any(|s| s.contains("material")), "{blender_path:?}");
        let short = help("validation", r"D:\m\a.jpg is too long for Blender once copied into the workspace, even under a short name: its path there would be 271 characters, and Blender can only open paths shorter than 260. Choose a shorter Workspace folder in Settings, for example C:\DMB.", "").unwrap();
        assert!(short.steps[1].contains("even a short name"), "{short:?}");
        // A DepotDownloader run that fails is not a missing program.
        let run = help("tool", "External tool failed", r"Tool C:\Tools\DepotDownloader\DepotDownloader.exe failed (exit code 1).").unwrap();
        assert_eq!(run.action.unwrap().page, "logs");
        assert!(run.cause.contains("stopped with an error"));
        for missing in [r"C:\Tools\DD does not exist. Select the DepotDownloader.exe inside the extracted DepotDownloader-windows-x64 folder, for example C:\Tools\DepotDownloader\DepotDownloader.exe.",
                        r"C:\Downloads\DepotDownloader-windows-x64.zip is the downloaded ZIP. Extract it first (right-click → Extract All), then select the DepotDownloader.exe inside the extracted folder."] {
            assert!(help("validation", missing, "").unwrap().cause.contains("could not find"), "{missing}");
        }
        let blender = help("tool", "External tool failed", r"Tool C:\Program Files\Blender Foundation\Blender 5.0\blender.exe failed (exit code 23).").unwrap();
        assert!(blender.steps.iter().any(|s| s.contains("Validate Blender")));
        assert!(help("cancelled", "Operation cancelled", "").is_none());
        assert!(help("busy", "Another operation is running", "Cancel it or wait for it to finish.").unwrap().cause.contains("still running"));
        // Steam sign-in failures, from real DepotDownloader runs: no saved
        // sign-in for a username and a QR code nobody could scan (issue #2).
        let password = help("tool", "External tool failed", concat!(
            r"Tool C:\DeadlockModdingTools\DepotDownloader\DepotDownloader.exe failed (exit code -532462766).", "\n",
            "stdout:\nEnter account password for \"example_account\": \r\nConnecting to Steam3... Done!\r\nLogging 'example_account' into Steam3...\n",
            "stderr:\nUnhandled exception. System.ArgumentException: LogOn requires a username and password or access token to be set in 'details'.\r\n",
            "   at SteamKit2.SteamUser.LogOn(LogOnDetails details)")).unwrap();
        assert!(password.cause.contains("no saved Steam sign-in"), "{password:?}");
        assert!(password.steps[0].contains("Sign in to Steam"));
        assert_eq!(password.action.unwrap().page, "setup");
        let qr = help("tool", "External tool failed", concat!(
            r"Tool C:\Users\me\Desktop\1\DepotDownloader-windows-x64\DepotDownloader.exe failed (exit code 1).", "\n",
            "stdout:\nConnecting to Steam3... Done!\r\nLogging in with QR code...\r\nError: InitializeSteam failed\r\n",
            "stderr:\nFailed to authenticate with Steam: Exception of type 'SteamKit2.AsyncJobFailedException' was thrown.")).unwrap();
        assert!(qr.cause.contains("QR code was not scanned"), "{qr:?}");
        assert!(qr.steps[0].contains("appears on screen"));
        let window = help("tool", "Steam sign-in did not finish", "The DepotDownloader sign-in window closed before the sign-in was saved (exit code 1). Enter your Steam password and Steam Guard code in that window.").unwrap();
        assert!(window.cause.contains("wrong password"), "{window:?}");
        // Issue #4: Silver's own werewolf.vmdl_c chosen as the tested cloth setup.
        let own = help("validation", concat!(
            "Cloth validation: The tested cloth reference is the hero's own game cloth, not a setup made for your replacement model. ",
            "To keep the hero's own hair and cloth, choose Preserve original physics. Check that failed: Compiled mesh inverse bind differs ",
            "from model skeleton: finger_ring_0_R (linear residual 0.000026627; translation residual 0.034709 mm; limits 0.0001 and 0.025 mm)"), "").unwrap();
        assert!(own.cause.contains("hero's own game model"), "{own:?}");
        assert!(own.steps[0].contains("Preserve original physics"));
        assert_eq!(own.action.unwrap().page, "physics");
        // A build started from a kept analysis list whose own check still finds open items (build.rs).
        for refused in [r"Review mesh mappings, materials, LODs and unskinned meshes before building. Inspection: C:\w\inspection.json",
                        "Model compilation stopped by vertex preflight:\nSkinned DMX mesh \"Body\": 600,000 source vertices exceeds the 524,288 animated vertex-cache limit. Choose Automatically split safely, or export separate skinned pieces and map all pieces to the original render node. Aim below about 450,000 vertices per piece, with room for UV/normal/material seams. Skinning must remain enabled; DiscardSkeleton is not a workaround."] {
            let found = help("validation", refused, "").unwrap();
            assert!(found.steps[0].contains("click Analyze project") && found.steps[0].contains("what is left"), "{found:?}");
            assert_eq!(found.action.unwrap().page, "build", "{refused}");
        }
        // Unknown tool failures still say where to look.
        assert_eq!(help("tool", "External tool failed", "Tool x.exe failed (exit code 9)").unwrap().action.unwrap().page, "logs");
    }
    /// An older Source 2 Viewer CLI given an option it does not know: 21.1's own answer to an
    /// unknown option ("Argument '…' is not recognized.", exit code 1), as the runner reports it.
    #[test]
    fn an_older_source_2_viewer_without_an_option_is_told_to_update() {
        let details = format!(
            "Tool C:\\Tools\\Source2Viewer\\Source2Viewer-CLI.exe failed (exit code 1).\nstdout:\nArgument '{}' is not recognized.\n\nstderr:\n\nFull stdout: C:\\w\\logs\\1.stdout\nFull stderr: C:\\w\\logs\\1.stderr",
            deadlock_pipeline::object_cloth::WITHOUT_CLOTH_FLAG
        );
        let found = help("tool", "External tool failed", &details).unwrap();
        assert_eq!(found.action.as_ref().unwrap().page, "settings");
        assert!(found.steps[0].starts_with("Update Source 2 Viewer CLI"), "{found:?}");
        assert!(found.cause.contains("older"), "{found:?}");
        // Another tool's unknown option is not taken for Source 2 Viewer.
        let other = help("tool", "External tool failed", "Tool C:\\Tools\\x.exe failed (exit code 1).\nstdout:\nArgument '--y' is not recognized.\n").unwrap();
        assert_eq!(other.action.unwrap().page, "logs");
    }
    /// A hero model that a newer Source 2 Viewer CLI decompiled into a source revision
    /// the app does not know (GitHub issue 13: 0.14.5 and Source 2 Viewer 21.2's
    /// ModelDoc30), as the build reported it, and the check's other refusal (both
    /// worded in `deadlock-model` modeldoc.rs `source_format`, whose own tests pin them).
    #[test]
    fn a_newer_source_2_viewer_source_format_says_to_update_the_app_or_use_the_previous_cli() {
        for message in [
            "Unsupported ModelDoc30 source format/GUID; refusing an unreviewed conversion.",
            "Unsupported ModelDoc31 source format/GUID; refusing an unreviewed conversion.",
            "Unsupported ModelDoc source version.",
        ] {
            for found in [
                help("validation", "Integrity check failed", message),
                help("validation", &format!("{message}: Integrity check failed: {message}"), ""),
            ] {
                let found = found.unwrap_or_else(|| panic!("no help for {message}"));
                assert!(found.cause.contains("Source 2 Viewer CLI is newer than this version of the app"), "{message}: {found:?}");
                assert!(found.steps[0].starts_with("Update Deadlock Mod Builder"), "{found:?}");
                assert!(found.steps[1].contains("previous Source 2 Viewer CLI"), "{found:?}");
                assert_eq!(found.action.unwrap().page, "settings");
            }
        }
    }
    /// A model file Blender cannot read, as model preparation reports it: the cause and
    /// the file come first, never the Blender setup.
    #[test]
    fn a_model_file_blender_cannot_read_points_to_the_file() {
        let run = |stdout: &str| format!("Tool C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe failed (exit code 1).\nstdout:\n{stdout}\nBlender quit\nstderr:\n\nFull stdout: C:\\w\\logs\\1.stdout\nFull stderr: C:\\w\\logs\\1.stderr");
        let ascii = help("tool", "External tool failed", &run(r"Error: ASCII FBX files are not supported 'C:\w\source\model.fbx'")).unwrap();
        assert!(ascii.cause.contains("ASCII"), "{ascii:?}");
        assert!(ascii.steps[0].contains("binary FBX") && ascii.steps[0].contains("glTF") && ascii.steps[0].contains(".blend"), "{ascii:?}");
        for details in [
            run(r#"Error: File format is not supported in file "C:\w\source\model.blend""#),
            run(r#"Error: Loading "C:\w\source\model.blend" failed: Failed to read blend file 'C:\w\source\model.blend': Missing DNA block"#),
            run(r"Error: Couldn't open file 'C:\w\source\model.fbx' (failed to read complete nested block, expected 9366 bytes, but only got 334)"),
            run("Error: Bad glTF: json error: Expecting value: line 1 column 1 (char 0)"),
            run("Error: Bad GLB: file size doesn't match"),
        ] {
            let found = help("tool", "External tool failed", &details).unwrap();
            assert!(found.cause.starts_with("Blender cannot read the file you chose"), "{details}: {found:?}");
            assert!(found.steps[1].contains("Character & model"), "{details}: {found:?}");
            // The same messages come for a gun file or an animation file: no button to one page.
            assert!(found.action.is_none(), "{details}");
            assert!(!found.steps.iter().any(|s| s.contains("Validate Blender")), "{details}: {found:?}");
        }
        assert!(!ascii.steps.iter().any(|s| s.contains("Validate Blender")));
        assert!(ascii.action.is_none());
        // An ability object's file keeps its own help.
        let object = help("validation", "The object's file could not be prepared", r"Error: ASCII FBX files are not supported 'C:\w\object-1\source\shape.fbx'").unwrap();
        assert_eq!(object.action.unwrap().page, "extras:objects");
    }
    /// A text file named .png as a replacement picture, as Analyze and the build report it.
    #[test]
    fn a_file_that_is_not_a_picture_points_to_extras() {
        let temp = tempfile::tempdir().unwrap();
        let fake = temp.path().join("icon.png");
        std::fs::write(&fake, b"not an image").unwrap();
        let message = deadlock_components::icons::readable_picture(&fake, "panorama/images/heroes/haze_card.vtex_c", &deadlock_core::CancellationToken::new())
            .unwrap_err()
            .to_string();
        assert!(message.contains(&fake.display().to_string()), "{message}");
        let help = help("validation", &message, "").unwrap();
        assert_eq!(help.action.unwrap().page, "extras");
        assert!(help.cause.contains("not a PNG or JPEG image"), "{}", help.cause);
        // The page marks a row "Not a picture" on the same words.
        let checks = include_str!("../../src/extras/pictureChecks.ts");
        assert!(checks.contains(&format!("export const PICTURE_NOT_READABLE = \"{}\";", deadlock_components::icons::PICTURE_NOT_READABLE)));
        // The older message without the file name gets the same help.
        assert_eq!(page("The image format could not be determined").as_deref(), Some("extras"));
    }
    /// A replacement picture whose file is gone, as Analyze and the build report it.
    #[test]
    fn a_replacement_picture_that_is_gone_says_to_choose_it_again() {
        let temp = tempfile::tempdir().unwrap();
        let gone = temp.path().join("card.png");
        let message = deadlock_components::icons::readable_picture(&gone, "panorama/images/heroes/haze_card.vtex_c", &deadlock_core::CancellationToken::new())
            .unwrap_err()
            .to_string();
        assert!(message.contains("The replacement picture") && message.contains("could not be used") && message.contains("(os error 2)"), "{message}");
        let picture = help("validation", &message, "").unwrap();
        assert!(picture.cause.contains("moved, renamed or deleted"), "{}", picture.cause);
        assert!(picture.steps[0].contains("Select screen") && picture.steps[0].contains("Extras → Icons"), "{:?}", picture.steps);
        assert!(picture.steps[1].contains("Choose the picture again"), "{:?}", picture.steps);
        assert_eq!(picture.action.as_ref().unwrap().page, "extras");
        // The same with the path gone (a folder that was removed).
        let folder = message.replace("(os error 2)", "(os error 3)");
        assert_eq!(help("validation", &folder, "").unwrap().cause, picture.cause);
        // A model file or a folder that is gone keeps the general help.
        assert_eq!(page(r"C:\Models\hero.fbx: The system cannot find the file specified. (os error 2)").as_deref(), Some("settings"));
    }
    /// The page compares error messages with the texts in `src/extras/effectTypes.ts`.
    #[test]
    fn the_page_knows_the_effect_command_messages() {
        let types = include_str!("../../src/extras/effectTypes.ts");
        for (name, text) in [
            ("EFFECTS_NOT_LOADED", crate::catalogs::EFFECTS_NOT_LOADED),
            ("EFFECTS_GAME_CHANGED", crate::catalogs::EFFECTS_GAME_CHANGED),
            ("EFFECTS_UNREAD", crate::catalogs::EFFECTS_UNREAD),
            ("EFFECT_UNKNOWN_PREFIX", deadlock_components::effect_trees::TREE_UNKNOWN),
            ("NO_OWN_COLOR_NOTE", deadlock_components::effect_trees::NO_OWN_COLOR_NOTE),
        ] {
            assert!(types.contains(&format!("export const {name} = '{text}';")) || types.contains(&format!("export const {name} = \"{text}\";")), "{name}");
        }
    }
    /// The Objects page compares these texts with `src/extras/objectTypes.ts`.
    #[test]
    fn the_page_knows_the_ability_object_messages() {
        let types = include_str!("../../src/extras/objectTypes.ts");
        for (name, text) in [
            ("OBJECTS_NO_GAME", crate::objects::OBJECTS_NO_GAME),
            ("OBJECTS_NO_BLENDER", crate::objects::OBJECTS_NO_BLENDER),
            ("OBJECT_NOT_OFFERED", deadlock_components::ability_objects::NOT_OFFERED),
            ("OBJECT_NOT_PREPARED", deadlock_preparation::ability_object::NOT_PREPARED),
            ("OBJECT_MODEL_FILE_GONE", deadlock_preparation::ability_object::MODEL_FILE_GONE),
            ("OBJECT_UNSUPPORTED_FILE", deadlock_preparation::ability_object::UNSUPPORTED_FILE),
            ("OBJECT_NEEDS_CURRENT_SDK", deadlock_components::ability_objects::NEEDS_CURRENT_SDK),
        ] {
            assert!(types.contains(&format!("export const {name} = \"{text}\";")), "{name}");
        }
        for (name, value) in [
            ("MAX_ABILITY_OBJECTS", deadlock_project::ability_objects::MAX_ABILITY_OBJECTS.to_string()),
            ("OBJECT_SCALE_MIN", deadlock_project::ability_objects::FIT_SCALE.0.to_string()),
            ("OBJECT_SCALE_MAX", deadlock_project::ability_objects::FIT_SCALE.1.to_string()),
            ("OBJECT_MAX_QUARTER_TURNS", deadlock_project::ability_objects::MAX_QUARTER_TURNS.to_string()),
        ] {
            assert!(types.contains(&format!("export const {name} = {value};")), "{name}");
        }
    }
    /// The build's own failure when an object's two decompiles (with and without its
    /// cloth) name different bones (`object_cloth::rest_from`).
    fn cloth_bones_differ() -> String {
        let vmdl = |bone: &str| format!("<!-- kv3 encoding:text:version{{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d}} format:modeldoc29:version{{3cec427c-1b0e-4d48-a90a-0436f33a6041}} -->\n{{\n\trootNode = \n\t{{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n\t\t\t{{\n\t\t\t\t_class = \"Skeleton\"\n\t\t\t\tchildren = \n\t\t\t\t[\n\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"Bone\"\n\t\t\t\t\t\tname = \"{bone}\"\n\t\t\t\t\t\torigin = [ 0.0, 0.0, 1.0 ]\n\t\t\t\t\t\tangles = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t}},\n\t\t\t\t]\n\t\t\t}},\n\t\t]\n\t}}\n}}\n");
        let message = deadlock_pipeline::object_cloth::rest_from(&vmdl("tail_0"), &vmdl("tail_1"), &Default::default()).unwrap_err().to_string();
        assert!(message.contains(deadlock_pipeline::object_cloth::OTHER_BONES), "{message}");
        message
    }
    /// The build's own failures for an object with cloth whose dropped game data cannot be put back,
    /// and for an object with parts kept in every level of detail whose decompile lacks what the
    /// bone marks, the bone order and the attachments prefab need, as the pipeline writes them.
    #[test]
    fn ability_object_game_data_and_level_messages_have_help() {
        use deadlock_pipeline::{object_cloth, object_levels};
        let header = "<!-- kv3 encoding:text:version{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d} format:modeldoc29:version{3cec427c-1b0e-4d48-a90a-0436f33a6041} -->";
        let bone = format!("{header}\n{{\n\trootNode = \n\t{{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n\t\t\t{{\n\t\t\t\t_class = \"Skeleton\"\n\t\t\t\tchildren = \n\t\t\t\t[\n\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"Bone\"\n\t\t\t\t\t\tname = \"tail_0\"\n\t\t\t\t\t\torigin = [ 0.0, 0.0, 1.0 ]\n\t\t\t\t\t\tangles = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t}},\n\t\t\t\t]\n\t\t\t}},\n\t\t]\n\t}}\n}}\n");
        let keys = "<!-- kv3 -->\n{\n\tcloth_ground_plane = \n\t{\n\t\ttrace_raise = 26.9\n\t}\n}\n";
        let odd_keys = "<!-- kv3 -->\n{\n\tcloth_ground_plane = \n\t{\n\n\t}\n}\n";
        let messages = [
            object_cloth::with_dropped_game_data(&bone, keys).unwrap_err().to_string(),
            object_cloth::with_dropped_game_data(&bone, odd_keys).unwrap_err().to_string(),
            object_levels::marked_bones(bone.clone(), &["tail_0".to_owned()].into()).unwrap_err().to_string(),
            object_levels::attachments_in_prefab(&bone, "models/sample/sample_attachments.vmdl_prefab").unwrap_err().to_string(),
        ];
        for message in &messages {
            let found = help("validation", message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.cause.contains("game data") || found.cause.contains("every level of detail"), "{message}: {found:?}");
            assert!(found.steps.iter().any(|s| s.contains("Logs")), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, "logs", "{message}");
        }
    }
    /// The bone-constraint check's refusal for cloth from a proxy mesh when a number differs from
    /// the game's by more than `CLOTH_PROXY_CONSTRAINT_ROUNDING` (2.1e-7 here).
    fn cloth_proxy_bound_refusal() -> String {
        use deadlock_components::write_back;
        let entry = |n: &str| format!("<!-- kv3 -->\n{{\n\tBoneConstraintList = \n\t[\n\t\t{{\n\t\t\tm_qOffset = [ 0.70309854, {n} ]\n\t\t}},\n\t]\n}}\n");
        let message = write_back::constraint_rounding_for(&Default::default(), &entry("0.00008665223"), &entry("0.00008686223"), true).unwrap_err();
        assert!(message.contains("allowed for cloth made from a proxy mesh"), "{message}");
        message
    }
    /// Ability object messages, as the commands and the build write them.
    #[test]
    fn ability_object_messages_have_help() {
        use deadlock_components::ability_objects as objects;
        let target = "models/abilities/haze_dagger_model.vmdl";
        for (message, words, page) in [
            (format!("Integrity check failed: {}", objects::NEEDS_CURRENT_SDK), "Reduced CSDK 13", "settings"),
            (format!("Integrity check failed: {}. Settings → Model compiler is set to the downloaded model toolset.", objects::NEEDS_CURRENT_SDK), "Reduced CSDK 13", "settings"),
            (crate::objects::OBJECTS_NO_GAME.to_owned(), "pak01_dir.vpk", "settings"),
            (crate::objects::OBJECTS_NO_BLENDER.to_owned(), "blender.exe", "settings"),
            (format!("Integrity check failed: {}: {target}", objects::NOT_OFFERED), "Reload assets", "extras:objects"),
            (format!("Integrity check failed: {}: C:\\files\\shape.fbx", deadlock_preparation::ability_object::NOT_PREPARED), "Prepare it again", "extras:objects"),
            (format!("Integrity check failed: {}: C:\\files\\gone.glb", deadlock_preparation::ability_object::NOT_PREPARED), "Change file…", "extras:objects"),
            // A file the object's model names that is gone: as the build says it, and in the details of the view's sentence.
            (format!("Integrity check failed: Object {target}: {}: C:\\files\\shape.bin", deadlock_preparation::ability_object::MODEL_FILE_GONE), "Put the file back", "extras:objects"),
            (format!("{}\n{}: C:\\files\\shape.bin", deadlock_preparation::ability_object::NOT_PREPARED, deadlock_preparation::ability_object::MODEL_FILE_GONE), "Put the file back", "extras:objects"),
            (format!("{}: C:\\files\\shape.pmx", deadlock_preparation::ability_object::UNSUPPORTED_FILE), "Choose file…", "extras:objects"),
            (format!("Integrity check failed: {}", objects::EMPTY_ROW), "Choose file…", "extras:objects"),
            (format!("Integrity check failed: {}: {target}_c", objects::OBJECT_CHANGED), "build again", "build"),
            ("Integrity check failed: Ability objects changed. Rebuild before installing.".to_owned(), "build again", "build"),
            (format!("Integrity check failed: {} (attachments): {target}", objects::COMPILED_DIFFERS), "Logs", "logs"),
            // The build's and the install check's words for the kinds that keep the game's own blocks.
            (format!("Integrity check failed: {} (animation decode key: the bones are listed as [\"base\", \"tip\", \"arm\"], the rebuilt skeleton as [\"base\", \"arm\", \"tip\"]): {target}", objects::KEPT_BLOCKS_REFUSED), "Logs", "logs"),
            (format!("Integrity check failed: {} (Collision is not open): {target}", objects::KEPT_BLOCKS_REFUSED), "Logs", "logs"),
            // Kept collision on a reordered skeleton, and cloth from a proxy mesh whose bones' names are given back.
            (format!("Integrity check failed: {} (physics bone tip is at position Some(2) in the game's skeleton and Some(1) in the rebuilt one): {target}", objects::KEPT_BLOCKS_REFUSED), "Logs", "logs"),
            (format!("Integrity check failed: {} (the cloth's bones: 3 of 4 names given back, status restored): {target}", objects::KEPT_BLOCKS_REFUSED), "Logs", "logs"),
            (format!("Integrity check failed: {} (ASEQ is not the game's block byte for byte): {target}_c", objects::KEPT_BLOCKS_CHANGED), "build again", "build"),
            // The words of the parts kept as the game's own and of the model data written back.
            (format!("Integrity check failed: {} (m_modelSkeleton.m_boneRotParent: bone tip differs in more than its sign: the game's [0.0, 0.0, 0.0, -1.0] / ours [0.0, 0.0, 0.1, 0.99]): {target}", objects::WRITTEN_REFUSED), "Logs", "logs"),
            (format!("Integrity check failed: {} (RestSigns is not open): {target}", objects::WRITTEN_REFUSED), "Logs", "logs"),
            // Cloth from a proxy mesh: a bone-constraint number past its own bound, as the check writes it.
            (format!("Integrity check failed: {} (m_modelInfo.m_keyValueText: {}): {target}", objects::WRITTEN_REFUSED, cloth_proxy_bound_refusal()), "Logs", "logs"),
            (format!("Integrity check failed: {} (m_meshGroups is not the value the build wrote): {target}_c", objects::WRITTEN_CHANGED), "build again", "build"),
            (format!("Integrity check failed: {} (the build kept [\"markers\"], the game's object has []): {target}_c", objects::KEPT_PARTS_CHANGED), "build again", "build"),
            // An object with cloth: the second decompile, without the cloth, as the build writes its failures.
            (format!("Integrity check failed: {}: {target}", deadlock_pipeline::object_cloth::NOT_WRITTEN), "Source 2 Viewer CLI", "settings"),
            (cloth_bones_differ(), "Logs", "logs"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(words)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// Preparing an ability object's file: the command's message with the
    /// details as `ability_object::prepare` answered them (staging, then
    /// Blender 5.3 and ability_object.py) for files that have no mesh or cannot
    /// be read.
    #[test]
    fn ability_object_files_that_fail_to_prepare_have_help() {
        let message = "The object's file could not be prepared";
        let script = include_str!("../crates/deadlock-preparation/resources/blender/ability_object.py");
        for (details, words) in [
            ("Validation error: The file has no visible mesh object to use as the ability object.", "visible mesh"),
            ("Validation error: The file has no polygons to use as the ability object.", "visible mesh"),
            ("Validation error: The prepared object has no points.", "visible mesh"),
            (r#"Tool C:\Blender\blender.exe failed (exit code 23).
stdout:
Error: File format is not supported in file "C:\files\shape.blend"
Blender 5.3.0 (hash 02f0899d78e3 built 2026-11-10 01:33:43)"#, "export or download it again"),
            (r#"Tool C:\Blender\blender.exe failed (exit code 23).
stdout:
Error: Loading "C:\files\shape.blend" failed: Failed to read blend file 'C:\files\shape.blend': Missing DNA block"#, "export or download it again"),
            (r"Error: ASCII FBX files are not supported 'C:\\w\\object-1\\source\\shape.fbx'", "binary FBX"),
            (r"Error: Couldn't open file 'C:\\w\\object-3\\source\\shape.fbx' (failed to read complete nested block, expected 9366 bytes, but only got 334)", "export or download it again"),
            ("Unsupported or invalid GLB 2 container.", ".glb"),
            ("expected ident at line 1 column 2", ".glb"),
            ("Missing or escaping glTF dependency: shape.bin", ".bin"),
            // As Blender answers when the file reaches it (ability_object.py run on its own).
            ("Error: Bad glTF: json error: Expecting value: line 1 column 1 (char 0)", ".glb"),
            ("Error: Bad GLB: file size doesn't match", ".glb"),
        ] {
            let found = help("validation", message, details).unwrap_or_else(|| panic!("no help for {details}"));
            assert!(found.steps.iter().any(|s| s.contains(words)), "{details}: {found:?}");
            assert_eq!(found.action.unwrap().page, "extras:objects", "{details}");
        }
        // Every other refusal of the script names what to do itself; a button beside it opens the object too.
        for refusal in script.lines().filter_map(|line| line.trim().strip_prefix("raise ValueError('")?.split('\'').next()) {
            let found = help("validation", message, &format!("Validation error: {refusal}"));
            assert!(found.as_ref().and_then(|f| f.action.as_ref()).is_none_or(|action| action.page == "extras:objects"), "{refusal}: {found:?}");
        }
        for sentence in ["The file has no visible mesh object to use as the ability object.", "The file has no polygons to use as the ability object."] {
            assert!(script.contains(sentence), "ability_object.py still says {sentence}");
        }
        // Blender itself not set: its own sentence.
        let found = help("validation", crate::objects::OBJECTS_NO_BLENDER, "No Blender is configured.").unwrap();
        assert_eq!(found.action.unwrap().page, "settings");
    }
    /// A sentence in Chinese ends as its English does, not in the middle of one that was cut.
    #[test]
    fn no_chinese_help_text_ends_in_the_middle_of_a_sentence() {
        for (english, shown) in chinese() {
            assert!(!shown.ends_with(['；', '，', '、', '：']) || !english.ends_with('.'), "{english}: {shown}");
        }
    }
    /// A mesh of the object without a direction at a point, as ability_object.py refuses it.
    #[test]
    fn an_object_with_faces_back_to_back_has_help() {
        assert!(include_str!("../crates/deadlock-preparation/resources/blender/ability_object.py").contains("'Invalid normal on ' + obj.get('dmb_part', obj.name)"), "the mesh is named as in the user's file");
        let found = help("validation", "The object's file could not be prepared", "Validation error: Invalid normal on Sheet").expect("help");
        assert!(found.cause.contains("back to back") && found.steps.iter().any(|s| s.contains("Shade Flat")), "{found:?}");
        let zh = translations("The object's file could not be prepared", Some(&found));
        assert!(zh.get(CHINESE).and_then(|s| s.help.as_ref()).is_some_and(|h| h.cause.contains("背靠背") && h.steps.iter().any(|s| s.contains("平直着色"))), "{zh:?}");
        assert_eq!(found.action.as_ref().map(|a| a.page.as_str()), Some("extras:objects"));
        assert!(!found.cause.contains("another one than in your file"), "{found:?}");
        // Another step's message keeps its own help.
        assert!(help("validation", "Something else", "Invalid normal on Sheet").is_none_or(|h| !h.cause.contains("back to back")));
    }
    /// How a model follows an object with several bones: the refusals as the
    /// build, the fit view and the install check write them.
    #[test]
    fn ability_object_follow_messages_have_help() {
        use deadlock_components::object_follow as follow;
        use deadlock_components::object_parts as parts;
        let canister = "models/heroes_wip/sample/sample_canister.vmdl_c";
        for (message, words) in [
            (format!("Integrity check failed: {}: {canister}", follow::SAME_SKELETON_CLOSED), "In one piece or By parts"),
            (format!("Integrity check failed: {}", follow::SAME_SKELETON_CLOSED), "In one piece or By parts"),
            (format!("Integrity check failed: {}", follow::SAME_SKELETON_NONE), "name your armature's bones"),
            (format!("Integrity check failed: {} (for example ability_bone).", follow::SAME_SKELETON_NAMES), "name your armature's bones"),
            (format!("Integrity check failed: {}: body follows tail.", follow::SAME_SKELETON_OTHER_BONE), "name your armature's bones"),
            (format!("Integrity check failed: {}: body.", follow::SAME_SKELETON_UNWEIGHTED), "name your armature's bones"),
            (format!("Integrity check failed: {} (main, full_top, full_bottom): bar follows metal_mid", follow::NOT_A_CARRIER), "bones the message lists"),
            (format!("Integrity check failed: {} (main): metal_mid", follow::NOT_A_CARRIER), "bones the message lists"),
            (format!("Integrity check failed: {}", follow::NO_CARRIERS), "Remove this row"),
            (format!("Integrity check failed: {}: sweep_body follows mine_base.", deadlock_pipeline::object_states::STATE_BONES), "bones that every state"),
            // A row that chose the frame too.
            (format!("Integrity check failed: {}: models/heroes_wip/sample/sample_door.vmdl", parts::FRAME_NOT_OFFERED), "Under Replace"),
            (format!("Integrity check failed: {}: {canister}", parts::FRAME_NOT_OFFERED), "Under Replace"),
            (format!("Integrity check failed: {}", parts::FRAME_ONE_PIECE), "choose By parts"),
            (format!("Integrity check failed: {}: root.", parts::FRAME_NOT_FOLLOWED), "Under Your parts"),
            (format!("Integrity check failed: {} (hinge_l, hinge_r).", parts::FRAME_LEAVES_EMPTY), "Under Your parts"),
            (format!("Integrity check failed: {}: body follows {{\"hinge_l\", \"root\"}}.", parts::FRAME_MIXED), "Under Your parts"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(words)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, "extras:objects", "{message}");
        }
        // The fit view shows the same sentences without the prefix.
        for message in [follow::SAME_SKELETON_NONE, follow::SAME_SKELETON_CLOSED, follow::NO_CARRIERS, parts::FRAME_NOT_OFFERED, parts::FRAME_ONE_PIECE, parts::FRAME_NOT_FOLLOWED, parts::FRAME_LEAVES_EMPTY, parts::FRAME_MIXED] {
            assert_eq!(help("validation", message, "").unwrap().action.unwrap().page, "extras:objects", "{message}");
        }
    }
    #[test]
    fn the_page_knows_the_ability_object_motion_line() {
        let types = include_str!("../../src/extras/objectTypes.ts");
        assert!(types.contains(&format!("export const OBJECT_MOTION_NOT_READ = \"{}\";", deadlock_pipeline::object_motion::NOT_READ)));
    }
    /// The page compares these sentences: TypeScript holds the same text.
    #[test]
    fn the_page_knows_the_made_clip_messages() {
        use deadlock_preparation::clip_making as making;
        let types = include_str!("../../src/motion/makeTypes.ts");
        for (name, text) in [
            ("NEEDS_PREPARED", making::NEEDS_PREPARED),
            ("NO_FIT", making::NO_FIT),
            ("READY_MADE_MODEL", making::READY_MADE_MODEL),
            ("UNRIGGED_MODEL", making::UNRIGGED_MODEL),
            ("NOT_MADE", making::NOT_MADE),
            ("SOURCE_MISSING", making::SOURCE_MISSING),
            ("ONLY_ANIMATION_FILES", making::ONLY_ANIMATION_FILES),
            ("GLTF_TOO_LONG", making::GLTF_TOO_LONG),
            ("CHANGED_WHILE_MAKING", making::CHANGED_WHILE_MAKING),
            ("ADDITIVE", making::ADDITIVE),
            ("MODEL_SPACE", making::MODEL_SPACE),
            ("SINGLE_POSE", making::SINGLE_POSE),
            ("SCALED", making::SCALED),
            ("SKELETON_DIFFERS", making::SKELETON_DIFFERS),
            ("SKELETON_ADVICE", making::SKELETON_ADVICE),
            ("NO_RIG", making::NO_RIG),
            ("NO_ACTION", making::NO_ACTION),
            ("PART_TOO_LONG", making::PART_TOO_LONG),
            ("MADE_NO_BLENDER", crate::made_clips::MADE_NO_BLENDER),
            ("MADE_SUPERSEDED", crate::made_clips::MADE_SUPERSEDED),
            ("MADE_NOT_A_ROW", crate::made_clips::MADE_NOT_A_ROW),
            ("MADE_CHANGED_SINCE_BUILD", deadlock_components::made_clips::CHANGED_SINCE_BUILD),
        ] {
            assert!(types.contains(&format!("export const {name} = \"{text}\";")), "{name}");
        }
        for (name, value) in [
            ("MAX_ACTION_CHARS", deadlock_project::made_clip::MAX_ACTION_CHARS.to_string()),
            ("MAX_PART_START", deadlock_project::made_clip::MAX_PART_START.to_string()),
            ("MAX_LOOP_BLEND", deadlock_project::made_clip::MAX_LOOP_BLEND.to_string()),
            ("MAX_HEIGHT_OFFSET", deadlock_project::made_clip::MAX_HEIGHT_OFFSET.to_string()),
        ] {
            assert!(types.contains(&format!("export const {name} = {value};")), "{name}");
        }
        let suffixes: Vec<String> = deadlock_project::made_clip::SOURCE_SUFFIXES.iter().map(|s| format!("\"{s}\"")).collect();
        assert!(types.contains(&format!("export const ANIMATION_FILE_SUFFIXES = [{}] as const;", suffixes.join(", "))), "the page takes the files the saved format takes");
    }
    /// Every message of making a clip from an animation, as Rust and Blender write it.
    #[test]
    fn made_clip_messages_have_help() {
        use deadlock_preparation::clip_making as making;
        let file = "C:\\anim\\moves.blend";
        for (message, words, page) in [
            (crate::made_clips::MADE_NO_BLENDER.to_owned(), "blender.exe", "settings"),
            (making::NEEDS_PREPARED.to_owned(), "Prepare model", "prepare"),
            (making::NO_FIT.to_owned(), "Prepare model", "prepare"),
            (making::READY_MADE_MODEL.to_owned(), "Rigged humanoid", "prepare"),
            (making::UNRIGGED_MODEL.to_owned(), "Rigged humanoid", "prepare"),
            (format!("{} (the bone spine_02 is missing). {}", making::SKELETON_DIFFERS, making::SKELETON_ADVICE), "Animate the file", "motion"),
            (format!("{} (the bone spine_02 is not where it was when you prepared). {}", making::SKELETON_DIFFERS, making::SKELETON_ADVICE), "Animate the file", "motion"),
            (making::NO_RIG.to_owned(), "Animate the file", "motion"),
            (making::ADDITIVE.to_owned(), "compiled clip file", "motion"),
            (making::MODEL_SPACE.to_owned(), "compiled clip file", "motion"),
            (making::SINGLE_POSE.to_owned(), "compiled clip file", "motion"),
            (making::SCALED.to_owned(), "compiled clip file", "motion"),
            (format!("{} (hand_R hangs below prop_scale).", making::SCALED_BONE), "compiled clip file", "motion"),
            (format!("{} (prop_scale).", making::SCALED_BONE), "compiled clip file", "motion"),
            ("The action Pose has fewer than two frames to sample.".to_owned(), "two frames", "motion"),
            ("The action Long is too long to sample (at most 20000 frames).".to_owned(), "two frames", "motion"),
            (format!("Integrity check failed: Validation error: {}: Wave ({file})", making::NOT_MADE), "make the clip again", "motion"),
            (format!("{}Wave.", making::NO_ACTION), "make the clip again", "motion"),
            (format!("{} (from 1.500 s the clip needs 1.833 s, the action has 2.833 s)", making::PART_TOO_LONG), "make the clip again", "motion"),
            (making::CHANGED_WHILE_MAKING.to_owned(), "make the clip again", "motion"),
            (format!("{} (271 characters; Blender opens paths shorter than 260), and the files beside it cannot be copied with it. Move it and the files beside it to a shorter folder, then choose it again.", making::GLTF_TOO_LONG), "shorter path", "motion"),
            (crate::made_clips::MADE_NOT_A_ROW.to_owned(), "make the clip again", "motion"),
            ("Choose the animation (action) the clip is made from: a name of 1 to 256 characters.".to_owned(), "make the clip again", "motion"),
            ("The part that plays must start from 0 to 3600 seconds into the animation.".to_owned(), "make the clip again", "motion"),
            ("The loop blend must be longer than 0 and at most 10 seconds.".to_owned(), "make the clip again", "motion"),
            (format!("{}: {file}", making::ONLY_ANIMATION_FILES), ".fbx", "motion"),
            (format!("{}: C:\\anim\\moves.vnmclip_c", making::ONLY_ANIMATION_FILES), ".gltf", "motion"),
            (deadlock_project::made_clip::NEEDS_ANIMATION_FILE.to_owned(), ".blend", "motion"),
            (format!("{} icons rows cannot.", deadlock_project::made_clip::ONLY_ANIMATIONS), ".blend", "motion"),
            (format!("Integrity check failed: {}", deadlock_components::made_clips::CHANGED_SINCE_BUILD), "build again", "build"),
            (deadlock_components::motion::UNSUPPORTED_SOURCE.to_owned(), "Make it from my animation", "motion"),
            // How a made clip plays on a menu screen (switched off in the app).
            (deadlock_project::made_clip::BAD_WAY.to_owned(), "Choose again how the clip plays", "motion"),
            (deadlock_components::made_clips::WAYS_OFF.to_owned(), "Remove the choice", "motion"),
            (format!("{} in the shop during a match the game repeats it, so it cannot play once and stop there. Choose to play it in a loop.", deadlock_components::made_clips::WAY_NOT_HERE), "how the clip plays", "motion"),
            (format!("{} (at 2.500 s, the animation has 2.000 s)", deadlock_components::made_clips::HOLD_PAST_END), "moment", "motion"),
            // The height of a made menu pose (switched off in the app).
            (deadlock_components::made_clips::HEIGHT_OFF.to_owned(), "Remove the height choice", "motion"),
            (deadlock_components::made_clips::HEIGHT_NOT_HELD.to_owned(), "Remove the height choice", "motion"),
            ("Your pose can be moved at most 48 in higher or lower.".to_owned(), "Higher or lower", "motion"),
            (format!("Integrity check failed: Validation error: {}", deadlock_preparation::blink::NO_LIDS), "Blink", "prepare"),
            ("The blink must come every 1 to 30 seconds, stay closed 0.03 to 1 seconds and close the lids 5 to 60 degrees.".to_owned(), "Blink", "prepare"),
            ("The blink must stay closed for less time than it takes to come again.".to_owned(), "Blink", "prepare"),
            // The face movement the app adds to the hero's own animations.
            (format!("Integrity check failed: {}", deadlock_preparation::face_track::BAD_AMOUNTS), "how far the eyes move", "prepare"),
            (format!("Integrity check failed: {}", deadlock_components::face_clips::CHANGED_SINCE_BUILD), "build again", "build"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(words)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// A made clip's animation file that is gone is called that, with the file, and is not sent to
    /// Settings (the message once read "Unsupported animation file" with the reader's "cannot find the
    /// file specified" and an Open Settings button).
    #[test]
    fn a_missing_animation_file_is_called_missing_without_settings() {
        use deadlock_preparation::clip_making as making;
        let temp = tempfile::tempdir().unwrap();
        let gone = temp.path().join("moves.blend");
        let error = crate::made_clips::missing_source(&gone).unwrap_err();
        assert_eq!(error.message, making::SOURCE_MISSING);
        assert_eq!(error.details, gone.display().to_string());
        assert_eq!(error.to_string(), format!("Your animation file was not found: {}", gone.display()));
        let help = error.help.expect("help");
        assert!(help.action.is_none(), "{help:?}");
        assert!(help.cause.contains("moved, renamed or deleted") && help.steps.iter().any(|s| s.contains("Change file")), "{help:?}");
        // The visible message is the title; the file is on the clip's card (and under Technical details).
        assert!(help.steps.iter().all(|s| !s.contains("the message names it")) && help.steps[0].contains("the clip's card names it"), "{help:?}");
        assert!(error.translations.get(CHINESE).and_then(|zh| zh.message.as_deref()).is_some_and(|zh| !zh.is_empty()), "the title has its Chinese");
        std::fs::write(&gone, b"blend").unwrap();
        assert!(crate::made_clips::missing_source(&gone).is_ok());
    }
    /// The page compares these sentences and lists: TypeScript holds the same.
    #[test]
    fn the_page_knows_the_taken_clip_messages() {
        use deadlock_components::hero_clips as taken;
        use deadlock_project::taken_clip as saved;
        let types = include_str!("../../src/motion/takenTypes.ts");
        for (name, text) in [
            ("TAKEN_TARGET_ADDITIVE", taken::TARGET_ADDITIVE),
            ("TAKEN_TARGET_SINGLE_POSE", taken::TARGET_SINGLE_POSE),
            ("TAKEN_TARGET_MODEL_SPACE", taken::TARGET_MODEL_SPACE),
            ("TAKEN_TARGET_SCALED", taken::TARGET_SCALED),
            ("TAKEN_TARGET_NOT_FULL", taken::TARGET_NOT_FULL),
            ("TAKEN_SOURCE_ADDITIVE", taken::SOURCE_ADDITIVE),
            ("TAKEN_SOURCE_MODEL_SPACE", taken::SOURCE_MODEL_SPACE),
            ("TAKEN_NO_SOURCE_HERO", taken::NO_SOURCE_HERO),
            ("TAKEN_NO_SOURCE_CLIP", taken::NO_SOURCE_CLIP),
            ("TAKEN_BODY_NOT_CARRIED", taken::BODY_NOT_CARRIED),
            ("TAKEN_OWN_BODY_NOT_CARRIED", taken::OWN_BODY_NOT_CARRIED),
            ("TAKEN_SOURCE_UNREADABLE", taken::SOURCE_UNREADABLE),
            ("TAKEN_PART_TOO_LONG", taken::PART_TOO_LONG),
            ("TAKEN_GAME_CHANGED", taken::GAME_CHANGED),
            ("TAKEN_CHANGED_SINCE_BUILD", taken::CHANGED_SINCE_BUILD),
            ("TAKEN_ONLY_ANIMATIONS", saved::ONLY_ANIMATIONS),
            ("TAKEN_NOT_BOTH", saved::NOT_BOTH),
            ("TAKEN_NO_FILE", saved::NO_FILE),
            ("TAKEN_BAD_SOURCE", saved::BAD_SOURCE),
            ("TAKEN_BAD_START", saved::BAD_START),
            ("TAKEN_SUPERSEDED", crate::taken_clips::TAKEN_SUPERSEDED),
            ("TAKEN_NOT_A_ROW", crate::taken_clips::TAKEN_NOT_A_ROW),
            ("TAKEN_NOT_A_CLIP", crate::taken_clips::TAKEN_NOT_A_CLIP),
            ("TAKEN_BAD_WAY", saved::BAD_WAY),
            ("TAKEN_WAYS_OFF", taken::WAYS_OFF),
            ("TAKEN_WAY_NOT_MENU", taken::WAY_NOT_MENU),
            ("TAKEN_WAY_LOOP_HELD", taken::WAY_LOOP_HELD),
            ("TAKEN_WAY_LOOP_PICKED", taken::WAY_LOOP_PICKED),
            ("TAKEN_WAY_ONCE_LOOPING", taken::WAY_ONCE_LOOPING),
            ("TAKEN_WAY_HOLD_NOT_OFFERED", taken::WAY_HOLD_NOT_OFFERED),
            ("TAKEN_WAY_NO_SHARED", taken::WAY_NO_SHARED),
            ("TAKEN_WAY_ONE_FRAME", taken::WAY_ONE_FRAME),
            ("TAKEN_BAD_TURN", saved::BAD_TURN),
            ("TAKEN_TURN_OFF", taken::TURN_OFF),
            ("TAKEN_TURN_NOT_HOVERED", taken::TURN_NOT_HOVERED),
            ("TAKEN_CAMERA_UNREAD", taken::CAMERA_UNREAD),
            ("TAKEN_HOLD_PAST_END", taken::HOLD_PAST_END),
        ] {
            assert!(types.contains(&format!("export const {name} = \"{text}\";")), "{name}");
        }
        assert!(types.contains(&format!("export const MAX_TAKEN_START = {};", saved::MAX_START)));
        assert!(types.contains(&format!("export const MAX_TAKEN_PATH_CHARS = {};", saved::MAX_PATH_CHARS)));
        let quoted = |names: &[&str]| names.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ");
        assert!(types.contains(&format!("export const TAKEN_ARM_BONES = [{}] as const;", quoted(taken::ARMS))));
        for (name, labels) in taken::SETS {
            assert!(types.contains(&format!("  {name}: [{}],", quoted(labels))), "{name}");
        }
    }
    /// Every message of taking a clip from another hero, as the build, the
    /// install check and the saved format write them.
    #[test]
    fn taken_clip_messages_have_help() {
        use deadlock_components::hero_clips as taken;
        use deadlock_project::taken_clip as saved;
        let wrap = |text: &str| format!("Integrity check failed: {text}");
        for (message, words, page) in [
            (wrap(taken::TARGET_ADDITIVE), "compiled clip file", "motion"),
            (wrap(taken::TARGET_SINGLE_POSE), "compiled clip file", "motion"),
            (wrap(taken::TARGET_MODEL_SPACE), "compiled clip file", "motion"),
            (wrap(taken::TARGET_SCALED), "compiled clip file", "motion"),
            (wrap(taken::TARGET_NOT_FULL), "compiled clip file", "motion"),
            (wrap(taken::SOURCE_ADDITIVE), "another of that hero's clips", "motion"),
            (wrap(taken::SOURCE_MODEL_SPACE), "another of that hero's clips", "motion"),
            (wrap(&format!("{}: models/heroes_wip/gone/gone.vmdl", taken::NO_SOURCE_HERO)), "choose another hero", "motion"),
            (wrap(&format!("{}: models/heroes_wip/abrams/clips/gone.vnmclip_c", taken::NO_SOURCE_CLIP)), "choose another hero", "motion"),
            (wrap(&format!("{} (Baba has no spine_0, spine_1, neck_0, head).", taken::BODY_NOT_CARRIED)), "hero list", "motion"),
            (wrap(&format!("{} (spine_0 hangs from pelvis on Haze and from collar on Other).", taken::BODY_NOT_CARRIED)), "hero list", "motion"),
            (wrap(&format!("{} (Sample has no pelvis, spine_1, spine_2).", taken::OWN_BODY_NOT_CARRIED)), "compiled clip file", "motion"),
            (wrap(&format!("{}: Unsupported compressed animation layout", taken::SOURCE_UNREADABLE)), "Logs", "motion"),
            (wrap(&format!("{} (from 0.900 s this clip needs 1.033 s, the other hero's clip has 1.533 s)", taken::PART_TOO_LONG)), "stretched", "motion"),
            (wrap(taken::GAME_CHANGED), "build again", "build"),
            (wrap(taken::CHANGED_SINCE_BUILD), "build again", "build"),
            (format!("{} icons rows cannot.", saved::ONLY_ANIMATIONS), "choose a game animation", "motion"),
            (saved::NOT_BOTH.to_owned(), "choose a game animation", "motion"),
            (saved::NO_FILE.to_owned(), "choose a game animation", "motion"),
            (saved::BAD_SOURCE.to_owned(), "choose a game animation", "motion"),
            (saved::BAD_START.to_owned(), "choose a game animation", "motion"),
            (crate::taken_clips::TAKEN_NOT_A_ROW.to_owned(), "choose a game animation", "motion"),
            (format!("{}: models/heroes_wip/fencer/clips/gone.vnmclip_c", crate::taken_clips::TAKEN_NOT_A_CLIP), "choose a game animation", "motion"),
            (wrap(taken::WAYS_OFF), "remove the choice", "motion"),
            (wrap(taken::WAY_NOT_MENU), "fits the game's length", "motion"),
            (wrap(taken::WAY_LOOP_HELD), "play the taken animation once", "motion"),
            (wrap(taken::WAY_LOOP_PICKED), "play the taken animation once", "motion"),
            (wrap(deadlock_components::motion::HOVER_LOOP_NO_STATE), "play the animation once", "motion"),
            (wrap(deadlock_components::motion::HOVER_LOOP_CHANGED), "build again", "build"),

            (wrap(deadlock_components::menu_cloth::MODEL_CHANGED), "build again", "build"),
            (wrap(taken::CAMERA_UNREAD), "steam has finished updating", "motion"),
            (wrap(taken::WAY_ONCE_LOOPING), "play the taken animation in a loop", "motion"),
            (wrap(taken::WAY_HOLD_NOT_OFFERED), "play the taken animation once (at the moment the hero is picked)", "motion"),
            (wrap(taken::WAY_NO_SHARED), "fits the game's length", "motion"),
            (wrap(taken::WAY_ONE_FRAME), "hold one moment of the taken animation instead", "motion"),
            (wrap(&format!("{} (at 4.000 s, the animation has 2.500 s)", taken::HOLD_PAST_END)), "within the length", "motion"),
            (saved::BAD_WAY.to_owned(), "choose again how", "motion"),
            (saved::BAD_TURN.to_owned(), "as the animation is made", "motion"),
            (wrap(taken::TURN_OFF), "as the animation is made", "motion"),
            (wrap(taken::TURN_NOT_HOVERED), "as the animation is made", "motion"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(&words.to_lowercase())), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// A taken row outside the saved format (its message names no clip, and
    /// it may be a menu clip of the Select screen page or a clip of Motion):
    /// the help names both places and the card's own labels, wherever the
    /// error is shown (a page's own check, Analyze, loading the assets).
    #[test]
    fn a_taken_row_outside_the_saved_format_is_helped_to_where_its_clip_is_listed() {
        let message = deadlock_project::taken_clip::BAD_SOURCE;
        for (title, details) in [("This clip cannot be taken from another hero", message.to_owned()), (message, String::new()), ("Select a valid character project", message.to_owned())] {
            let found = help("validation", title, &details).unwrap_or_else(|| panic!("no help for {title}"));
            let steps = found.steps.join(" ");
            assert!(steps.contains("on the Select screen page under Menu animations") && steps.contains("on the Motion page"), "{steps}");
            assert!(steps.contains("Under Your replacement, choose A game animation") && steps.contains("click Remove"), "{steps}");
            assert!(!steps.contains("How the replacement is made"), "{steps}");
            assert!(found.steps.iter().all(|s| s.ends_with('.')), "{steps}");
        }
    }
    /// A clip the app cannot write is refused for one reason, and the help
    /// explains that reason and no other.
    #[test]
    fn a_refused_clip_s_help_explains_the_one_reason_that_applies() {
        use deadlock_components::hero_clips as taken;
        use deadlock_preparation::clip_making as made;
        let reasons = ["on top of other clips", "one still pose", "whole model", "grow or shrink"];
        for (message, own) in [
            (taken::TARGET_ADDITIVE, reasons[0]), (taken::TARGET_SINGLE_POSE, reasons[1]), (taken::TARGET_MODEL_SPACE, reasons[2]), (taken::TARGET_SCALED, reasons[3]),
            (made::ADDITIVE, reasons[0]), (made::SINGLE_POSE, reasons[1]), (made::MODEL_SPACE, reasons[2]), (made::SCALED, reasons[3]),
            (&format!("{} (hand_R hangs below prop_scale).", made::SCALED_BONE), reasons[3]),
        ] {
            let cause = help("validation", message, &format!("Integrity check failed: {message}")).unwrap_or_else(|| panic!("no help for {message}")).cause;
            assert!(cause.contains(own), "{message}: {cause}");
            for other in reasons.iter().filter(|r| **r != own) {
                assert!(!cause.contains(other), "{message}: the help also says {other}: {cause}");
            }
        }
        // A reason without a sentence of its own names none.
        let cause = help("validation", taken::TARGET_NOT_FULL, "").unwrap().cause;
        assert!(reasons.iter().all(|r| !cause.contains(r)), "{cause}");
    }
    /// Effect edit build messages, as `effect_build.rs` and `service.rs` write them.
    #[test]
    fn effect_edit_build_messages_point_to_extras_or_a_new_build() {
        use deadlock_components::effect_build::{EFFECT_CHANGED, EFFECT_NOT_IN_GAME};
        for (message, step, page) in [
            (format!("Integrity check failed: {EFFECT_NOT_IN_GAME}: particles/abilities/ghost/ghost_blood_bomb_explode.vpcf_c"), "Reload assets", "extras"),
            (format!("Integrity check failed: {EFFECT_CHANGED}: particles/weapon_fx/ghost/ghost_tracer.vpcf_c"), "build again", "build"),
            ("Integrity check failed: Effect edits changed. Rebuild before installing.".to_owned(), "build again", "build"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps[0].contains(step), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// The map pictures' messages, as the engine and the app write them.
    #[test]
    fn map_picture_messages_have_help() {
        use deadlock_components::map_pictures as map;
        let note = format!("{}: no picture compiler is set up.", map::STORED_UNCOMPRESSED);
        for (kind, message, details, words, page) in [
            ("validation", map::MAP_NO_GAME.to_owned(), "No game archive is configured.", "pak01_dir.vpk", Some("settings")),
            ("integrity", format!("Integrity check failed: {}", map::MAP_NO_GAME), "", "pak01_dir.vpk", Some("settings")),
            ("validation", map::SHEET_CHANGED.to_owned(), "models/hideout/materials/sheet_color_psd_1.vtex_c", "Update the app", Some("extras")),
            ("validation", map::UNKNOWN_PICTURE.to_owned(), "sheet/1", "remove that map picture", Some("extras")),
            ("validation", map::MAP_TEXTURES_OFF.to_owned(), "The map pictures switch is off.", "Update the app", None),
            ("validation", note, "", "Reduced CSDK 13", Some("settings")),
        ] {
            let found = help(kind, &message, details).unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(words)), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page), page.map(str::to_owned), "{message}");
        }
    }
    /// The Extras catalog and effect editor messages, as the commands write them.
    #[test]
    fn item_icon_messages_have_help() {
        use deadlock_components::item_icons;
        let target = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
        for (message, words, page) in [
            (crate::items::ITEMS_NO_GAME.to_owned(), "pak01_dir.vpk", "settings"),
            (crate::items::ITEMS_NOT_LOADED.to_owned(), "Reload assets", "extras"),
            (crate::items::ITEMS_GAME_CHANGED.to_owned(), "Reload assets", "extras"),
            (format!("Integrity check failed: {}", item_icons::ITEM_ICON_CHANGED), "Reload assets", "extras"),
            (format!("Integrity check failed: {}: {target}", item_icons::NOT_AN_ITEM_ICON), "Reload assets", "extras"),
            (format!("Integrity check failed: {}: the game has no ability definitions (scripts/abilities.vdata_c).", item_icons::ITEM_ICONS_UNREADABLE), "pak01_dir.vpk", "settings"),
            (format!("Integrity check failed: {}", item_icons::EMPTY_ROW), "Changed only", "extras"),
            (format!("This picture is replaced both in Extras → Icons and in Extras → Items: {target}. Remove one of them."), "Changed only", "extras"),
            (format!("Two enabled item icon replacements use the same picture: {target}"), "Changed only", "extras"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(words)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
        // The switch has that name on the page.
        assert!(include_str!("../../src/extras/Items.tsx").contains("{t(\"Changed only\")}"));
        // The project check's own messages, as validation reports them.
        let rows = |value: serde_json::Value| serde_json::from_value::<Vec<deadlock_project::customization::ResourceReplacement>>(value).unwrap();
        for (items, icons) in [
            (rows(serde_json::json!([{"target": target}, {"target": target}])), vec![]),
            (rows(serde_json::json!([{"target": target}])), rows(serde_json::json!([{"target": target}]))),
        ] {
            let message = deadlock_project::item_icons::validate(&items, &icons).unwrap_err().to_string();
            assert!(help("validation", &message, "").is_some(), "{message}");
        }
    }
    /// Renamed items: the real messages of the build, the install check and the project check.
    #[test]
    fn item_name_messages_have_help() {
        use deadlock_components::item_names;
        use deadlock_project::item_names::{ItemNameRow, clean_name, validate_rows};
        let temp = tempfile::tempdir().unwrap();
        let row = |item: &str| ItemNameRow { item: item.into(), enabled: true, name: "New Name".into() };
        let nowhere = temp.path().join("pak01_dir.vpk");
        let missing = item_names::stage(&nowhere, &[row("upgrade_sample")], temp.path()).unwrap_err().to_string();
        let folder = item_names::folder(&nowhere);
        std::fs::create_dir_all(&folder).unwrap();
        let english = "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t\t\"upgrade_sample\"\t\"Sample\"\r\n\t}\r\n}\r\n";
        std::fs::write(folder.join("citadel_gc_mod_names_english.txt"), english).unwrap();
        let unknown = item_names::stage(&nowhere, &[row("upgrade_gone")], &temp.path().join("out")).unwrap_err().to_string();
        let seasonal = folder.with_file_name("citadel_christmas_items");
        std::fs::create_dir_all(&seasonal).unwrap();
        std::fs::write(seasonal.join("citadel_christmas_items_english.txt"), "\"lang\"\n{\n\"Tokens\"\n{\n\"upgrade_winter\" \"Winter\"\n}\n}\n").unwrap();
        let seasonal = item_names::stage(&nowhere, &[row("upgrade_winter")], &temp.path().join("out")).unwrap_err().to_string();
        assert!(seasonal.contains(item_names::SEASONAL_ITEM), "{seasonal}");
        std::fs::write(folder.join("citadel_gc_mod_names_english.txt"), format!("{english}\"upgrade_sample\" \"x\"\r\n").replace("\t}\r\n}", "\"upgrade_sample\" \"twice\"\r\n\t}\r\n}")).unwrap();
        let not_carried = item_names::stage(&nowhere, &[row("upgrade_sample")], &temp.path().join("out")).unwrap_err().to_string();
        assert!(not_carried.contains(item_names::NOT_CARRIED), "{not_carried}");
        for (message, step, page) in [
            (missing, "pak01_dir.vpk", "settings"),
            (not_carried, "pak01_dir.vpk", "settings"),
            (unknown, "remove its row", "extras"),
            (seasonal, "remove its row", "extras"),
            (format!("Integrity check failed: {}", item_names::GAME_NAMES_CHANGED), "build the mod again", "build"),
            (format!("Integrity check failed: {}", item_names::ITEM_NAMES_CHANGED), "build again", "build"),
            (format!("Validation failed: {}", item_names::ITEM_NAMES_CHANGED), "build again", "build"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
        let mut project_messages: Vec<String> = ["", &"a".repeat(33), "two\nlines", "a%b", "#a"].iter().map(|n| clean_name(n).unwrap_err().to_string()).collect();
        project_messages.push(validate_rows(&[row("upgrade_a"), row("UPGRADE_A")]).unwrap_err().to_string());
        project_messages.push(validate_rows(&[row("upgrade a")]).unwrap_err().to_string());
        project_messages.push(validate_rows(&[ItemNameRow { name: " A".into(), ..row("upgrade_a") }]).unwrap_err().to_string());
        project_messages.push(validate_rows(&(0..=deadlock_project::item_names::MAX_ITEM_NAMES).map(|i| row(&format!("upgrade_{i}"))).collect::<Vec<_>>()).unwrap_err().to_string());
        for message in project_messages {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert_eq!(found.action.unwrap().page, "extras", "{message}");
        }
    }
    /// The page's row helpers hold the same limits and messages as Rust.
    #[test]
    fn the_page_knows_the_item_name_rules() {
        use deadlock_project::item_names as rules;
        let types = include_str!("../../src/extras/itemNames.ts");
        for (name, text) in [
            ("NAME_EMPTY", rules::NAME_EMPTY),
            ("NAME_TOO_LONG", rules::NAME_TOO_LONG),
            ("NAME_ONE_LINE", rules::NAME_ONE_LINE),
            ("NAME_REFUSED_CHAR", rules::NAME_REFUSED_CHAR),
            ("NAME_LEADING_HASH", rules::NAME_LEADING_HASH),
        ] {
            assert!(types.contains(&format!("export const {name} = {};", serde_json::to_string(text).unwrap())), "{name}");
        }
        for (name, value) in [("MAX_ITEM_NAMES", rules::MAX_ITEM_NAMES), ("MAX_NAME_CHARS", rules::MAX_NAME_CHARS)] {
            assert!(types.contains(&format!("export const {name} = {value};")), "{name}");
        }
        let chars: Vec<String> = rules::REFUSED_CHARS.iter().map(|c| c.to_string()).collect();
        assert!(types.contains(&format!("export const REFUSED_CHARS = {} as const;", serde_json::to_string(&chars).unwrap())));
        assert!(types.contains("Item names support at most ${MAX_ITEM_NAMES} renamed items."));
    }
    /// Hero tags: the real messages of the build, the install check, the page's
    /// command and the project check.
    #[test]
    fn hero_tag_messages_have_help() {
        use deadlock_components::hero_tags;
        use deadlock_project::hero_tags::{HeroTagRow, clean_tag, validate_rows};
        let temp = tempfile::tempdir().unwrap();
        let row = |slot: u8| HeroTagRow { slot, enabled: true, text: "Sample".into() };
        let model = "models/heroes_wip/sample/sample.vmdl";
        let archive = |definitions: Option<&str>| {
            let tree = temp.path().join("tree");
            let _ = std::fs::remove_dir_all(&tree);
            let mut names = vec!["readme.txt".to_owned()];
            deadlock_core::safety::atomic_write(&tree.join("readme.txt"), b"sample".to_vec()).unwrap();
            if let Some(text) = definitions {
                deadlock_core::safety::atomic_write(&tree.join("scripts/heroes.vdata"), text.as_bytes().to_vec()).unwrap();
                names.push("scripts/heroes.vdata".into());
            }
            let pak = temp.path().join("game/pak18_dir.vpk");
            std::fs::create_dir_all(pak.parent().unwrap()).unwrap();
            let _ = std::fs::remove_file(&pak);
            deadlock_vpk::write_vpk(&tree, &names, &pak, None, 2, &mut || Ok(())).unwrap();
            deadlock_vpk::Vpk::open(&pak).unwrap()
        };
        let unknown = hero_tags::stage(&archive(None), model, &[row(1)]).unwrap_err().to_string();
        assert!(unknown.contains(hero_tags::TAGS_UNKNOWN) && unknown.contains(hero_tags::KEYS_NO_DEFINITIONS), "{unknown}");
        let definitions = format!(r##"{{ hero_sample = {{ m_strModelName = "{model}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] }} }}"##);
        let vpk = archive(Some(&definitions));
        let missing = hero_tags::stage(&vpk, model, &[row(1)]).unwrap_err().to_string();
        let folder = hero_tags::folder(&vpk.path);
        std::fs::create_dir_all(&folder).unwrap();
        let english = "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t\t\"Citadel_Sample_HeroTag_1\"\t\"One\"\r\n\t}\r\n}\r\n";
        std::fs::write(folder.join("citadel_heroes_english.txt"), english).unwrap();
        let tag_missing = hero_tags::stage(&vpk, model, &[row(2)]).unwrap_err().to_string();
        assert!(tag_missing.contains(hero_tags::TAG_MISSING) && tag_missing.contains("Citadel_Sample_HeroTag_2"), "{tag_missing}");
        std::fs::write(folder.join("citadel_heroes_english.txt"), english.replace("\t}\r\n}", "\t\t\"Citadel_Sample_HeroTag_1\"\t\"Twice\"\r\n\t}\r\n}")).unwrap();
        let not_carried = hero_tags::stage(&vpk, model, &[row(1)]).unwrap_err().to_string();
        assert!(not_carried.contains(hero_tags::NOT_CARRIED), "{not_carried}");
        for (message, step, page) in [
            (unknown, "pak01_dir.vpk", "select:tags"),
            (tag_missing, "remove the hero tags", "select:tags"),
            (missing, "pak01_dir.vpk", "settings"),
            (not_carried, "pak01_dir.vpk", "settings"),
            (crate::hero_tags::TAGS_NO_GAME.to_owned(), "pak01_dir.vpk", "settings"),
            (format!("Integrity check failed: {}", hero_tags::GAME_TEXT_CHANGED), "build the mod again", "build"),
            (format!("Integrity check failed: {}", hero_tags::HERO_TAGS_CHANGED), "build again", "build"),
            (format!("Validation failed: {}", hero_tags::HERO_TAGS_CHANGED), "build again", "build"),
            // What installing a package whose tags differ from the project's says first (build.rs).
            (format!("Integrity check failed: The project changed since this mod was built (its hero, its model or its extras), or the mod was built by an older version of the app. {}", deadlock_pipeline::build::BUILD_AGAIN), "Build mod", "build"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
        let mut project_messages: Vec<String> = ["", &"a".repeat(25), "two\nlines", "a%b", "#a"].iter().map(|n| clean_tag(n).unwrap_err().to_string()).collect();
        project_messages.push(validate_rows(&[row(1), row(1)]).unwrap_err().to_string());
        project_messages.push(validate_rows(&[row(4)]).unwrap_err().to_string());
        project_messages.push(validate_rows(&[HeroTagRow { text: " A".into(), ..row(1) }]).unwrap_err().to_string());
        project_messages.push(validate_rows(&[row(1), row(2), row(3), row(1)]).unwrap_err().to_string());
        for message in project_messages {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert_eq!(found.action.unwrap().page, "select:tags", "{message}");
        }
    }
    /// The hero's tag and icon colors: the project check's real message.
    #[test]
    fn hero_color_messages_have_help() {
        let colors = deadlock_project::hero_colors::HeroColors { tag_words: Some("#abc".into()), ..Default::default() };
        let message = colors.validate().unwrap_err().to_string();
        let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
        assert!(found.steps.iter().any(|s| s.contains("#1a2b3c")), "{found:?}");
        assert_eq!(found.action.unwrap().page, "select:tags", "{message}");
        // The style file writer: a file it does not know, and no rule to change or add after.
        use deadlock_components::hero_styles::{TagPattern, restyle_abilities, restyle_tags};
        let edit = vec![("hero_sample".to_owned(), deadlock_project::hero_colors::HeroColors { ability_icons: Some("#123456".into()), tag_words: Some("#654321".into()), ..Default::default() })];
        let form = restyle_tags(b"not a style file", &edit, TagPattern::Alike).unwrap_err().to_string();
        let mut data = vec![1, 2, 3, 4, 0, 0];
        data.extend(b"CitadelHeroAbilities CitadelAbilityIcon{overflow: noclip;}");
        let blocks = [("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())];
        let mut style = vec![0u8; 16];
        style[4..6].copy_from_slice(&12u16.to_le_bytes());
        style[8..12].copy_from_slice(&8u32.to_le_bytes());
        style[12..16].copy_from_slice(&3u32.to_le_bytes());
        style.resize(16 + 36, 0);
        for (i, (name, bytes)) in blocks.iter().enumerate() {
            style.resize((style.len() + 15) & !15, 0);
            let (start, entry) = (style.len(), 16 + 12 * i);
            style.extend(bytes);
            style[entry..entry + 4].copy_from_slice(name.as_bytes());
            style[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
            style[entry + 8..entry + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        }
        let size = style.len() as u32;
        style[..4].copy_from_slice(&size.to_le_bytes());
        let no_rule = restyle_abilities(&style, &edit).unwrap_err().to_string();
        // The build and the install: the hero's classes not known, the switch, colours or definitions changed since.
        let fixture = deadlock_vpk::Vpk::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
        let mut receipt = deadlock_components::hero_tags::TagsReceipt::default();
        let classes = deadlock_components::hero_tags::stage_colors(&fixture, "models/heroes_wip/sample/sample.vmdl", &edit[0].1, &mut receipt).unwrap_err().to_string();
        assert!(classes.contains(deadlock_components::hero_tags::CLASSES_UNKNOWN), "{classes}");
        let switched = format!("Validation failed: {}", deadlock_components::hero_styles::SWITCHED_OFF);
        let changed = format!("Integrity check failed: {}", deadlock_components::hero_tags::HERO_COLORS_CHANGED);
        let heroes = format!("Integrity check failed: {}", deadlock_components::hero_tags::GAME_HEROES_CHANGED);
        for (message, step, page) in [
            (form, "verify", "settings"),
            (no_rule, "Game color", "select:tags"),
            (classes, "pak01_dir.vpk", "settings"),
            (switched, "Game color", "select:tags"),
            (changed, "build again", "build"),
            (heroes, "build the mod again", "build"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// The hero's name area: the project check's and the style writer's real messages.
    #[test]
    fn name_area_messages_have_help() {
        use deadlock_components::name_area;
        use deadlock_project::name_area::NameArea;
        let wide = NameArea { width: Some(900), ..Default::default() };
        let limits = wide.validate().unwrap_err().to_string();
        let edit = vec![("hero_sample".to_owned(), NameArea { width: Some(600), ..Default::default() })];
        let form = name_area::restyle_logo(b"not a style file", &edit).unwrap_err().to_string();
        let mut data = vec![1, 2, 3, 4, 0, 0];
        data.extend(b"#Other{opacity: 1;}");
        let blocks = [("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())];
        let mut style = vec![0u8; 16];
        style[4..6].copy_from_slice(&12u16.to_le_bytes());
        style[8..12].copy_from_slice(&8u32.to_le_bytes());
        style[12..16].copy_from_slice(&3u32.to_le_bytes());
        style.resize(16 + 36, 0);
        for (i, (name, bytes)) in blocks.iter().enumerate() {
            style.resize((style.len() + 15) & !15, 0);
            let (start, entry) = (style.len(), 16 + 12 * i);
            style.extend(bytes);
            style[entry..entry + 4].copy_from_slice(name.as_bytes());
            style[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
            style[entry + 8..entry + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        }
        let size = style.len() as u32;
        style[..4].copy_from_slice(&size.to_le_bytes());
        let no_rule = name_area::restyle_roster(&style, &edit).unwrap_err().to_string();
        let switched = format!("Validation failed: {}", name_area::SWITCHED_OFF);
        let fixture = deadlock_vpk::Vpk::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
        let mut receipt = deadlock_components::hero_tags::TagsReceipt::default();
        let classes = deadlock_components::hero_tags::stage_area(&fixture, "models/heroes_wip/sample/sample.vmdl", &edit[0].1, &mut receipt).unwrap_err().to_string();
        assert!(classes.contains(deadlock_components::hero_tags::AREA_CLASSES_UNKNOWN), "{classes}");
        let changed = format!("Integrity check failed: {}", deadlock_components::hero_tags::AREA_CHANGED);
        for (message, step, page) in [
            (limits, "Game's area", "select:name"),
            (classes, "pak01_dir.vpk", "settings"),
            (changed, "build again", "build"),
            (form, "verify", "settings"),
            (no_rule, "Game's area", "select:name"),
            (switched, "Game's area", "select:name"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// The app's shared package for hero tags: every sentence an install or
    /// its line can show (the real messages where a test can make them).
    #[test]
    fn shared_package_messages_have_help() {
        use deadlock_pipeline::shared_package::{self as shared, AddonFile, SharedKind};
        let holder = |unreadable: bool| AddonFile { name: "pak02_dir.vpk".into(), holds: if unreadable { vec![] } else { vec![SharedKind::HeroText] }, unreadable };
        let below = shared::choose_slot(&[holder(false)], &[SharedKind::HeroText]).unwrap_err().to_string();
        let below_unread = shared::choose_slot(&[holder(true)], &[SharedKind::HeroText]).unwrap_err().to_string();
        // A loaded file holding a style file the package carries (its colors).
        let style = AddonFile { name: "pak02_dir.vpk".into(), holds: vec![SharedKind::TagStyle], unreadable: false };
        let below_style = shared::choose_slot(&[style], &[SharedKind::HeroText, SharedKind::TagStyle]).unwrap_err().to_string();
        assert!(below_style.contains("style file for the hero tags") && below_style.contains("colors"), "{below_style}");
        let found = help("validation", &below_style, "").unwrap();
        assert!(found.cause.contains("style files"), "{found:?}");
        assert!(below.contains("also carries") && below_unread.contains("could not be read"), "{below} / {below_unread}");
        // A loaded file holding the style file for the hero's name, while the package carries a name area.
        let name = AddonFile { name: "pak02_dir.vpk".into(), holds: vec![SharedKind::NameStyle], unreadable: false };
        let below_name = shared::choose_slot(&[name], &[SharedKind::HeroText, SharedKind::NameStyle, SharedKind::RosterStyle]).unwrap_err().to_string();
        assert!(below_name.contains("style file for the hero's name") && below_name.contains("name area"), "{below_name}");
        let found = help("validation", &below_name, "").unwrap();
        assert!(found.cause.contains("the hero's name") && found.steps[0].contains("higher number"), "{found:?}");
        let full: Vec<AddonFile> = (2..=99).map(|n| AddonFile { name: shared::slot_name(n), holds: vec![], unreadable: false }).collect();
        let no_free = shared::choose_slot(&full, &[SharedKind::HeroText]).unwrap_err().to_string();
        let temp = tempfile::tempdir().unwrap();
        let unreadable = crate::shared_tags::load(&{
            let path = temp.path().join(crate::shared_tags::VALUES_FILE);
            std::fs::write(&path, b"[").unwrap();
            path
        })
        .unwrap_err();
        let failed = |text: &str| format!("Integrity check failed: {text}");
        for (message, step, page) in [
            (below.clone(), "higher number", Some("build")),
            (format!("{}: {below_unread}", crate::shared_tags::NOT_APPLIED), "higher number", Some("build")),
            (no_free, "remove a mod", Some("build")),
            (format!("{}: {}", crate::shared_tags::NOT_APPLIED, shared::older_in_the_way("pak02_dir.vpk", "Sample mod")), "build that mod again", Some("build")),
            (failed(&format!("{} (pak05_dir.vpk).", shared::NOT_OURS)), "rebuild the tags file", Some("build")),
            (failed(shared::SLOT_RANGE), "rebuild the tags file", Some("build")),
            (failed(&format!("{}: pak02_dir.vpk.", shared::NOT_READ_BACK)), "rebuild the tags file", Some("build")),
            (failed(shared::BASE_MOVED), "rebuild the tags file", Some("build")),
            (failed(shared::STYLES_MOVED), "rebuild the tags file", Some("build")),
            (failed(&format!("{} (pak02_dir.vpk).", shared::OFF_HERE)), "mod manager", Some("build")),
            (failed(&format!("{} (pak02_dir.vpk).", shared::IN_USE)), "close the game", Some("build")),
            (failed(deadlock_components::hero_tags::OLD_BUILD), "build the mod again", Some("build")),
            (failed(shared::SHARED_NUMBER), "another number", Some("build")),
            (failed(&unreadable), "move it away", None),
            (failed(&format!("{} (C:/state/shared-values.json): access denied", crate::shared_tags::VALUES_NOT_SAVED)), "can be written", None),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page), page.map(str::to_owned), "{message}");
        }
        // The shared package is written again without a new install: its problems after an
        // install point at Installed mods' button, named as the page names it.
        assert!(include_str!("../../src/build/heroTagsCheck.tsx").contains("export const REBUILD = () => t('Rebuild the tags file');"));
        for message in [below.clone(), failed(&format!("{} (pak02_dir.vpk).", shared::OFF_HERE)), failed(&format!("{} (pak02_dir.vpk).", shared::IN_USE))] {
            let found = help("validation", &message, "").unwrap();
            assert!(found.steps.iter().any(|s| s.contains("click Rebuild the tags file on Build & install → Installed mods")), "{message}: {found:?}");
            assert!(!found.steps.iter().any(|s| s.contains("install again") || s.contains("install a mod of the app again")), "{message}: {found:?}");
        }
        // The install's line (`summary`), one problem at a time.
        use shared::{Dropped, Outcome, Reconciled, Repairs, Stranded};
        use std::path::PathBuf;
        let line = |outcome: Outcome| shared::summary(&Reconciled { outcome, winners: vec![], read_back: vec![], hidden: vec![] }).unwrap();
        let deleted = |left: Vec<PathBuf>, stranded: Vec<Stranded>, dropped: Vec<Dropped>| Outcome::Deleted {
            removed: vec![],
            left,
            switched_off: vec![],
            repairs: Repairs { restored: vec![], stranded },
            dropped,
        };
        let keys = [1, 2, 3].map(|n| format!("Citadel_Sample_HeroTag_{n}"));
        let stranded = Stranded { private: PathBuf::from("addons/.dmb-check-0--pak05_dir.vpk.tmp"), original: PathBuf::from("addons/pak05_dir.vpk") };
        let reason = format!("{}: Citadel_Sample_HeroTag_1.", deadlock_components::hero_tags::TAG_MISSING);
        let hidden = shared::summary(&Reconciled { outcome: deleted(vec![], vec![], vec![]), winners: vec![], read_back: vec![], hidden: vec!["pak08_dir.vpk".into()] }).unwrap();
        assert!(hidden.contains("pak08_dir.vpk"), "{hidden}");
        // What a loaded file that cannot be read gives, as the install's line says it.
        let addons = temp.path().join("addons");
        std::fs::create_dir_all(&addons).unwrap();
        std::fs::write(addons.join("pak12_dir.vpk"), b"not a package").unwrap();
        let files = shared::scan(&addons).unwrap().files;
        let unread = format!("{}: {}", crate::shared_tags::NOT_APPLIED, crate::shared_tags::message(shared::sources(&addons, &files).unwrap_err()));
        assert!(unread.contains("pak12_dir.vpk"), "{unread}");
        // The check's line when the app's record of its package cannot be read.
        std::fs::remove_file(addons.join("pak12_dir.vpk")).unwrap();
        let state = temp.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join(crate::shared_tags::STATE_FILE), b"[").unwrap();
        let game = deadlock_project::Settings { deadlock: temp.path().join("deadlock").display().to_string(), ..Default::default() };
        std::fs::create_dir_all(temp.path().join("deadlock/game/citadel/addons")).unwrap();
        let record = crate::shared_tags::check(&state, &game, Ok(Default::default())).doubt.unwrap();
        assert!(record.contains(crate::shared_tags::STATE_UNREADABLE), "{record}");
        for (message, step, page) in [
            (record, "record of its shared package", "build"),
            (hidden, "remove that mod", "build"),
            (unread, "check that the file is complete", "build"),
            (format!("{}: The app's install records (C:/state/installed-vpks.json) {}.", crate::shared_tags::NOT_APPLIED, shared::LEFT_AS_IS), "move that file away", "build"),
            (line(Outcome::SwitchedOff { files: vec![PathBuf::from("addons/pak02_dir.vpk.off")], repairs: Repairs::default() }), "mod manager", "build"),
            (line(deleted(vec![PathBuf::from("addons/pak03_dir.vpk")], vec![], vec![])), "close the game", "build"),
            (line(deleted(vec![], vec![stranded], vec![])), "own name", "build"),
            (line(deleted(vec![], vec![], vec![Dropped { keys, reason }])), "remove the hero tags", "select:tags"),
            (format!("Hero tags: {} (C:/state/shared-package.json): access denied.", crate::shared_tags::STATE_NOT_KEPT), "can be written", ""),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.map(|a| a.page).unwrap_or_default(), page, "{message}");
        }
    }
    /// The app's items file: every sentence its writes, its line, its check and
    /// its commands can show (the real messages where a test can make them).
    #[test]
    fn items_file_messages_have_help() {
        use crate::items_file as file;
        use deadlock_pipeline::items_package::{self as items, AddonFile, Outcome, Wanted};
        use deadlock_pipeline::shared_package::{Repairs, Stranded};
        use std::path::PathBuf;
        let wanted = Wanted { pictures: ["panorama/images/items/weapon/basic_magazine_psd.vtex_c".to_owned()].into(), names: true };
        let holder = |pictures: bool, names: bool, unreadable: bool| AddonFile {
            name: "pak02_dir.vpk".into(),
            pictures: if pictures { wanted.pictures.clone() } else { Default::default() },
            names,
            unreadable,
        };
        let below_pictures = items::choose_slot(&[holder(true, false, false)], &wanted).unwrap_err().to_string();
        let below_names = items::choose_slot(&[holder(false, true, false)], &wanted).unwrap_err().to_string();
        let below_unread = items::choose_slot(&[holder(false, false, true)], &wanted).unwrap_err().to_string();
        let full: Vec<AddonFile> = (2..=99).map(|n| AddonFile { name: format!("pak{n:02}_dir.vpk"), pictures: Default::default(), names: false, unreadable: false }).collect();
        let no_free = items::choose_slot(&full, &wanted).unwrap_err().to_string();
        let failed = |text: &str| format!("Integrity check failed: {text}");
        let not_applied = |text: &str| format!("{}: {text}", file::NOT_APPLIED);
        // The record and the check's doubt, as they come.
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::create_dir_all(temp.path().join("addons")).unwrap();
        let place = file::Place { state: state.clone(), addons: temp.path().join("addons"), archive: temp.path().join("pak01_dir.vpk") };
        std::fs::write(state.join(file::VALUES_FILE), b"[").unwrap();
        let record = file::load(&place).unwrap_err();
        let record_doubt = file::check(&place, &|_, _| true, &|_| None).doubt.unwrap();
        std::fs::write(state.join(file::STATE_FILE), b"[").unwrap();
        let state_doubt = file::check(&place, &|_, _| true, &|_| None).doubt.unwrap();
        assert!(state_doubt.contains(file::STATE_FILE), "{state_doubt}");
        // The line, one problem at a time.
        let empty = file::ItemsRecord::default();
        let line = |outcome: Outcome, notes: &[String]| file::summary(&outcome, &empty, &[], notes).unwrap();
        let deleted = |left: Vec<PathBuf>, stranded: Vec<Stranded>| Outcome::Deleted { removed: vec![], left, switched_off: vec![], repairs: Repairs { restored: vec![], stranded } };
        let stranded = Stranded { private: PathBuf::from("addons/.dmb-check-0--pak05_dir.vpk.tmp"), original: PathBuf::from("addons/pak05_dir.vpk") };
        let target = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
        for (message, step, page) in [
            (failed(&below_pictures), "higher number", "build"),
            (failed(&below_names), "higher number", "build"),
            (not_applied(&below_unread), "higher number", "build"),
            (failed(&no_free), "remove a mod", "build"),
            (failed(&format!("{}: pak05_dir.vpk.", items::NOT_OURS)), "wait until steam", "build"),
            (failed(&format!("{}: pak05_dir.vpk.", items::NOT_READ_BACK)), "wait until steam", "build"),
            (failed(items::NAMES_MOVED), "wait until steam", "build"),
            (failed(&format!("{}: pak99_dir.vpk.", items::IN_USE)), "close the game", "build"),
            (failed(items::ITEMS_NUMBER), "another number", "build"),
            (failed(items::PACK_IN_ADDONS), "another folder", ""),
            (failed(items::PACK_EMPTY), "apply item changes", "extras"),
            (failed(items::PACK_NAME), "pak50_dir.vpk", ""),
            (failed(deadlock_components::items_file::OLD_BUILD), "build the mod again", "build"),
            (failed(&format!("{}: {target}.", deadlock_components::items_file::NEEDS_COMPILER)), "remove this picture", "extras"),
            (not_applied(&record), "can be written", ""),
            (record_doubt, "can be written", ""),
            (state_doubt, "can be written", ""),
            (format!("Items: {} (C:/state/items-file.json): access denied.", file::STATE_NOT_KEPT), "can be written", ""),
            (failed(&format!("{} (C:/state/items-values.json): access denied", file::RECORD_NOT_SAVED)), "can be written", ""),
            (line(Outcome::SwitchedOff { files: vec![PathBuf::from("addons/pak99_dir.vpk.off")], repairs: Repairs::default() }, &[]), "mod manager", "build"),
            (line(deleted(vec![PathBuf::from("addons/pak98_dir.vpk")], vec![]), &[]), "close the game", "build"),
            (line(deleted(vec![], vec![stranded]), &[]), "own name", "build"),
            (line(deleted(vec![], vec![]), &[format!("{}: {target} (Sample mod). Apply that project's item changes again.", file::PICTURE_NOT_KEPT)]), "made again", "extras"),
            (line(deleted(vec![], vec![]), &[format!("{}: {target} (Sample mod). Apply that project's item changes again.", file::PICTURE_CHANGED)]), "made again", "extras"),
            (format!("Items: the app's items file pak99_dir.vpk now holds 1 item picture and 0 item names of Sample mod. {} pak40_dir.vpk.", file::HOLDERS), "remove those mods", "build"),
            (failed(file::NO_SUCH_ROW), "open build & install", "build"),
            (crate::installed_mods::ITEMS_OFF.to_owned(), "deadlock folder", "settings"),
            (crate::installed_mods::NO_ADDONS.to_owned(), "deadlock folder", "settings"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.clone().map(|a| a.page).unwrap_or_default(), page, "{message}");
            // No help of the hero tags file for a line of the items file.
            assert!(!found.steps.iter().any(|s| s.contains("tags file")), "{message}: {found:?}");
        }
    }
    /// The app's map textures file: every sentence its writes, its line, its
    /// check, its pack and its commands can show (the real messages where a test can make them).
    #[test]
    fn map_textures_file_messages_have_help() {
        use crate::map_textures_file as file;
        use deadlock_components::map_pictures as list;
        use deadlock_pipeline::map_package::{self as map, AddonFile, Outcome};
        use deadlock_pipeline::shared_package::{Repairs, Stranded};
        use deadlock_project::map_textures as rows;
        use std::path::PathBuf;
        let sheet = "models/hideout/materials/sheet_color_psd_1.vtex_c".to_owned();
        let wanted: std::collections::BTreeSet<String> = [sheet.clone()].into();
        let holder = |unreadable: bool| AddonFile { name: "pak02_dir.vpk".into(), sheets: if unreadable { Default::default() } else { wanted.clone() }, unreadable };
        let below = map::choose_slot(&[holder(false)], &wanted).unwrap_err().to_string();
        let below_unread = map::choose_slot(&[holder(true)], &wanted).unwrap_err().to_string();
        let full: Vec<AddonFile> = (2..=99).map(|n| AddonFile { name: format!("pak{n:02}_dir.vpk"), sheets: Default::default(), unreadable: false }).collect();
        let no_free = map::choose_slot(&full, &wanted).unwrap_err().to_string();
        let failed = |text: &str| format!("Integrity check failed: {text}");
        let not_applied = |text: &str| format!("{}: {text}", file::NOT_APPLIED);
        // The record and the check's doubt, as they come.
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::create_dir_all(temp.path().join("addons")).unwrap();
        let place = file::Place { state: state.clone(), addons: temp.path().join("addons"), archive: temp.path().join("pak01_dir.vpk") };
        let game = file::GameSheets::read(&place.archive, list::catalog());
        std::fs::write(state.join(file::VALUES_FILE), b"[").unwrap();
        let record = file::load(&place).unwrap_err();
        let record_doubt = file::check(&place, &|_, _| true, list::catalog(), &game).doubt.unwrap();
        std::fs::write(state.join(file::STATE_FILE), b"[").unwrap();
        let state_doubt = file::check(&place, &|_, _| true, list::catalog(), &game).doubt.unwrap();
        assert!(state_doubt.contains(file::STATE_FILE), "{state_doubt}");
        // The line, one problem at a time.
        let empty = file::MapRecord::default();
        let kept = file::MapState::default();
        let line = |outcome: Outcome, skipped: &[(&str, &str)]| {
            let painted = file::Painted { skipped: skipped.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect(), ..Default::default() };
            file::summary(&outcome, &empty, &kept, &painted).unwrap()
        };
        let deleted = |left: Vec<PathBuf>, stranded: Vec<Stranded>| Outcome::Deleted { removed: vec![], left, switched_off: vec![], repairs: Repairs { restored: vec![], stranded } };
        let stranded = Stranded { private: PathBuf::from("addons/.dmb-check-0--pak05_dir.vpk.tmp"), original: PathBuf::from("addons/pak05_dir.vpk") };
        let written = map::Written {
            path: PathBuf::from("addons/pak99_dir.vpk"),
            size: 1,
            sha256: String::new(),
            entries: vec![],
            removed: vec![],
            left: vec![],
            switched_off: vec![],
            repairs: Repairs::default(),
            holders: vec!["pak40_dir.vpk".into()],
        };
        for (message, step, page) in [
            (failed(&below), "higher number", "build"),
            (not_applied(&below_unread), "higher number", "build"),
            (failed(&no_free), "remove a mod", "build"),
            (failed(&format!("{}: pak05_dir.vpk.", map::NOT_OURS)), "wait until steam", "build"),
            (failed(&format!("{}: pak05_dir.vpk.", map::NOT_READ_BACK)), "wait until steam", "build"),
            (failed(&format!("{}: pak99_dir.vpk.", map::IN_USE)), "close the game", "build"),
            (failed(map::MAP_NUMBER), "another number", "build"),
            (failed(map::PACK_IN_ADDONS), "another folder", ""),
            (failed(map::PACK_EMPTY), "apply map texture changes", "extras"),
            (failed(map::PACK_NAME), "pak50_dir.vpk", ""),
            (not_applied(&record), "can be written", ""),
            (record_doubt, "can be written", ""),
            (state_doubt, "can be written", ""),
            (format!("Map textures: {} (C:/state/map-textures-file.json): access denied.", file::STATE_NOT_KEPT), "can be written", ""),
            (failed(&format!("{} (C:/state/map-textures-values.json): access denied", file::RECORD_NOT_SAVED)), "can be written", ""),
            (not_applied(&format!("{}: C:/pictures/poster.png (hideout_portraits/1).", file::SOURCE_UNREADABLE)), "choose the picture again", "extras"),
            (line(Outcome::SwitchedOff { files: vec![PathBuf::from("addons/pak99_dir.vpk.off")], repairs: Repairs::default() }, &[]), "mod manager", "build"),
            (line(deleted(vec![PathBuf::from("addons/pak98_dir.vpk")], vec![]), &[]), "close the game", "build"),
            (line(deleted(vec![], vec![stranded]), &[]), "own name", "build"),
            (line(deleted(vec![], vec![]), &[("hideout_portraits/1", file::PICTURE_NOT_KEPT)]), "apply map texture changes", "extras"),
            (line(deleted(vec![], vec![]), &[("hideout_portraits/1", list::NOT_IN_THIS_VERSION)]), "not in this version", "extras"),
            (line(Outcome::Written(written), &[]), "remove those mods", "build"),
            (failed(file::NO_SUCH_ROW), "open build & install", "build"),
            (failed(rows::PICTURE_TWICE), "one row", "extras"),
            (failed(rows::NO_PICTURE_FILE), "png or jpeg", "extras"),
            (failed(rows::UNKNOWN_FIT), "fit, fill or stretch", "extras"),
            (failed(rows::TOO_MANY), "256", "extras"),
            (failed(rows::BAD_PICTURE_ID), "remove the row", "extras"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.clone().map(|a| a.page).unwrap_or_default(), page, "{message}");
            // No help of the hero tags file or the items file for a line of the map textures file.
            assert!(!found.steps.iter().any(|s| s.contains("tags file") || s.contains("item changes")), "{message}: {found:?}");
            // A step that sends the user to Installed mods to write the file names its button by its words.
            for s in &found.steps {
                assert!(!s.contains("write the map textures file again") && !s.contains("write the file again"), "{message}: {s}");
                if s.to_lowercase().contains("then ") && s.contains("Installed mods") {
                    assert!(s.contains("click Apply map texture changes on Build & install → Installed mods"), "{message}: {s}");
                }
            }
        }
    }
    /// The hero's name picture: the real messages of the SVG check, the build,
    /// the install check and the project check.
    #[test]
    fn traced_name_picture_messages_have_help() {
        // The sentences as `trace_png` returns them (pinned by deadlock-components tests/name_trace.rs).
        use deadlock_components::name_trace as trace;
        for (message, step) in [
            (format!("Integrity check failed: {}", trace::NOTHING_TO_TRACE), "transparent background"),
            (format!("Integrity check failed: {}", trace::NOT_TRACED), "choose the png again"),
            (format!("Integrity check failed: {}", trace::TRACED_TOO_LARGE), "plain lettering"),
            (format!("Integrity check failed: {}", trace::PNG_TOO_LARGE), "4096 pixels"),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, "select:name", "{message}");
        }
        // A file that is not a picture, and a damaged PNG, as the user reads them (the decoder's words follow).
        let cancel = deadlock_components::CancellationToken::new();
        for raw in [&b"not a picture"[..], &b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..]] {
            let error = crate::app::AppError::from(trace::trace_png(raw, &cancel).unwrap_err());
            assert!(error.message.contains(trace::NOT_READ), "{error:?}");
            let found = help(&error.kind, &error.message, &error.details).unwrap_or_else(|| panic!("no help for {error:?}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains("save the picture again as a png")), "{error:?}: {found:?}");
            assert_eq!(found.action.unwrap().page, "select:name", "{error:?}");
        }
    }
    #[test]
    fn a_name_picture_the_app_cannot_open_has_help() {
        let temp = tempfile::tempdir().unwrap();
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        let error = app.name_picture_source(std::path::Path::new("relative-name.png")).unwrap_err();
        assert_eq!(error.message, crate::name_trace::NOT_OPENED);
        let found = error.help.clone().unwrap_or_else(|| panic!("no help for {error:?}"));
        assert!(found.steps.iter().any(|s| s.to_lowercase().contains("choose the file itself")), "{found:?}");
        assert_eq!(found.action.unwrap().page, "select:name");
    }
    #[test]
    fn name_picture_messages_have_help() {
        use deadlock_components::name_pictures as names;
        use deadlock_project::name_pictures::{validate_rows, NameLayout, NamePictureRow};
        let refused = |text: &[u8]| names::check_svg(text).unwrap_err().to_string();
        let row = |target: &str, source: &str| NamePictureRow { target: target.into(), enabled: true, source: source.into(), original_sha256: None, layout: None };
        const TARGET: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
        let mut fingerprint = row(TARGET, "a.svg");
        fingerprint.original_sha256 = Some("ab".into());
        let empty: Vec<u8> = vec![];
        let mut layout = vec![0u8; 16];
        layout[4] = 12;
        for (message, step, page) in [
            (refused(b"not a picture"), "plain svg", "select:name"),
            (refused(b"<svg viewBox=\"0 0 1 1\" xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>"), "plain svg", "select:name"),
            (refused(&vec![b' '; names::MAX_SVG_BYTES as usize + 1]), "under 2 mb", "select:name"),
            (refused(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"), "viewbox", "select:name"),
            (refused(b"<svg viewBox=\"0 0 1 1\" xmlns=\"http://www.w3.org/2000/svg\"><image href=\"data:image/png;base64,iVBORw0KGgo=\"/></svg>"), "no embedded or linked picture", "select:name"),
            (format!("Integrity check failed: {}", names::SWITCHED_OFF), "remove the name picture", "select:name"),
            (format!("Integrity check failed: {}", names::NOT_THE_NAME), "choose your svg file again", "select:name"),
            (format!("Integrity check failed: {}", names::NO_NAME), "pak01_dir.vpk", "select:name"),
            (names::write(&layout, "<svg/>").unwrap_err().to_string(), "keep the game's lettering", "select:name"),
            (names::check_written(&layout, &empty, b"").unwrap_err().to_string(), "keep the game's lettering", "select:name"),
            (format!("Integrity check failed: {}", names::GAME_CHANGED), "build the mod again", "build"),
            (format!("Integrity check failed: {}", names::NAME_CHANGED), "build the mod again", "build"),
            (format!("Validation failed: {}", names::NAME_CHANGED), "build the mod again", "build"),
            (validate_rows(&[row("panorama/images/heroes/sample_psd.vtex_c", "a.svg")]).unwrap_err().to_string(), "choose your svg file again", "select:name"),
            (validate_rows(&[row(TARGET, "a.png")]).unwrap_err().to_string(), "choose your svg file again", "select:name"),
            (validate_rows(&[fingerprint]).unwrap_err().to_string(), "choose your svg file again", "select:name"),
            (validate_rows(&[row(TARGET, "a.svg"), row(TARGET, "b.svg")]).unwrap_err().to_string(), "choose your svg file again", "select:name"),
            (validate_rows(&[NamePictureRow { layout: Some(NameLayout { size: 10, ..NameLayout::default() }), ..row(TARGET, "a.svg") }]).unwrap_err().to_string(), "choose your svg file again", "select:name"),        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps.iter().any(|s| s.to_lowercase().contains(step)), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
    }
    /// The page's row helpers hold the same limits and messages as Rust.
    #[test]
    fn the_page_knows_the_hero_tag_rules() {
        use deadlock_project::hero_tags as rules;
        let types = include_str!("../../src/extras/heroTags.ts");
        for (name, text) in [
            ("TAG_EMPTY", rules::TAG_EMPTY),
            ("TAG_TOO_LONG", rules::TAG_TOO_LONG),
            ("TAG_ONE_LINE", rules::TAG_ONE_LINE),
            ("TAG_REFUSED_CHAR", rules::TAG_REFUSED_CHAR),
            ("TAG_LEADING_HASH", rules::TAG_LEADING_HASH),
            ("TAG_SLOT", rules::TAG_SLOT),
            ("KEYS_NO_DEFINITIONS", deadlock_components::hero_tags::KEYS_NO_DEFINITIONS),
            ("KEYS_NOT_LOADED", deadlock_components::hero_tags::KEYS_NOT_LOADED),
            ("KEYS_DISABLED", deadlock_components::hero_tags::KEYS_DISABLED),
            ("KEYS_NOT_THREE", deadlock_components::hero_tags::KEYS_NOT_THREE),
            ("KEYS_DIFFERENT", deadlock_components::hero_tags::KEYS_DIFFERENT),
            ("TEXT_MISSING", deadlock_components::hero_tags::TEXT_MISSING),
            ("ONE_COPY_NOTE", deadlock_components::hero_tags::ONE_COPY_NOTE),
        ] {
            assert!(types.contains(&format!("export const {name} = {};", serde_json::to_string(text).unwrap())), "{name}");
        }
        for (name, value) in [("MAX_HERO_TAGS", rules::MAX_HERO_TAGS), ("MAX_TAG_CHARS", rules::MAX_TAG_CHARS)] {
            assert!(types.contains(&format!("export const {name} = {value};")), "{name}");
        }
        let chars: Vec<String> = deadlock_project::item_names::REFUSED_CHARS.iter().map(|c| c.to_string()).collect();
        assert!(types.contains(&format!("export const REFUSED_CHARS = {} as const;", serde_json::to_string(&chars).unwrap())));
    }
    #[test]
    fn extras_and_effect_editor_messages_lead_to_reload_assets() {
        for message in [
            "Load this character’s assets first".to_owned(),
            crate::catalogs::EFFECTS_NOT_LOADED.to_owned(),
            crate::catalogs::EFFECTS_GAME_CHANGED.to_owned(),
            format!("{}: particles/abilities/ghost/ghost_tracer.vpcf_c", deadlock_components::effect_trees::TREE_UNKNOWN),
        ] {
            let found = help("validation", &message, "").unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.steps[0].contains("Reload assets"), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, "extras", "{message}");
        }
    }
    /// A row of the extras that Analyze and the build refuse: the help says where the row is changed,
    /// by the names the pages have.
    #[test]
    fn a_refused_row_of_the_extras_says_where_it_is_changed() {
        let help_of = |message: String| crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone())).help.unwrap_or_else(|| panic!("no help for {message}"));
        let (sound, clip) = ("sounds/heroes/a/fire.vsnd_c", "models/heroes/a/idle.vnmclip_c");
        let no_file = "Add a source file for each enabled character replacement, or remove its empty row.";
        let no_destination = "Choose which hero asset to replace. Find character assets first.";
        use deadlock_components::row_names;
        // The name picture's file is gone: the program's own message.
        let gone_name = || match deadlock_components::name_pictures::read_svg(std::path::Path::new(r"C:\no such folder\name.svg")) {
            Err(deadlock_core::CoreError::Integrity(message)) => message,
            other => panic!("{other:?}"),
        };
        for (message, page, words) in [
            (format!("Sound {sound}: {no_file}"), "extras:audio", vec!["Replaced only", "Select screen", "Choose a file"]),
            (format!("Icon 2: {no_file}"), "extras:icons", vec!["Changed", "Choose a file"]),
            (format!("Animation {clip}: {no_file}"), "motion:others", vec!["Motion page", "Other saved rows", "Choose a file"]),
            (format!("Effect own.vpcf_c: {no_destination}"), "extras:effects:replace", vec!["Replace a file", "Choose destination", "Remove replacement"]),
            (format!("Animation own.glb: {no_destination}"), "motion:others", vec!["Motion page", "Other saved rows", "the game clip it replaces"]),
            ("Choose an image discovered for the selected hero in the current game VPK: panorama/images/a.vtex_c".into(), "extras", vec!["Reload assets", "Choose destination", "Remove replacement"]),
            (format!("Select a discovered audio target for the current hero: {sound}"), "extras", vec!["Reload assets", "Choose destination"]),
            ("Select a discovered effects target for the current hero: particles/a.vpcf_c".into(), "extras", vec!["Reload assets", "Choose destination"]),
            // Loading the assets again is not enough: the saved row keeps the old file's fingerprint.
            (format!("Sound {sound}: This game asset changed since selection (a game update). Open Extras, click Reload assets, then click Keep my replacement, or remove it."), "extras:audio", vec!["Reload assets", "Keep my replacement", "Remove replacement", "choose your file again"]),
            (format!("Item icon panorama/images/a.vtex_c: {}", deadlock_components::item_icons::ITEM_ICON_CHANGED), "extras:items", vec!["Reload assets", "Changed only", "Changed by a game update", "Keep my replacement", "Remove replacement", "Apply item changes, or Analyze and build"]),
            ("Icon panorama/images/a.vtex_c: The game image changed after selection (a game update). Open Extras, click Reload assets, then click Keep my replacement, or remove it.".into(), "extras:icons", vec!["Reload assets", "Keep my replacement", "Remove replacement", "choose your file again"]),
            ("The game material cloth changed since you chose it (a game update). Open Extras, click Reload assets, check the color and click Keep my color, or remove it.".into(), "extras", vec!["Reload assets", "Keep my color", "Remove color"]),
            (deadlock_components::name_pictures::SAVED_FOR_ANOTHER.into(), "select:name", vec!["Reload assets", "Name picture", "Keep my replacement"]),
            // A picture that is changed on the Select screen page: the button opens that page.
            (format!("{} panorama/images/a.vtex_c: {}", row_names::ROSTER, deadlock_components::icons::SELECT_SCREEN_CHANGED), "select:roster", vec!["Reload assets", "Select screen", "Keep my replacement"]),
            (format!("{} panorama/images/a.vtex_c: {}", row_names::ABILITY, deadlock_components::icons::SELECT_SCREEN_CHANGED), "select:abilities", vec!["Reload assets", "Select screen", "Keep my replacement"]),
            (format!(r"{} panorama/images/a.vtex_c: The replacement picture C:\files\a.png (it replaces panorama/images/a.vtex_c) could not be used: C:\files\a.png: The system cannot find the file specified. (os error 2)", row_names::ROSTER), "select:roster", vec!["Select screen", "Choose the picture again"]),
            (format!(r"{} panorama/images/a.vtex_c: {}: C:\files\a.png (it replaces panorama/images/a.vtex_c). No.", row_names::ABILITY, deadlock_components::icons::PICTURE_NOT_READABLE), "select:abilities", vec!["Select screen", "PNG or JPEG"]),
            (format!(r"{} panorama/images/a.vtex_c: The replacement picture C:\files\a.png (it replaces panorama/images/a.vtex_c) could not be used: C:\files\a.png: The system cannot find the file specified. (os error 2)", row_names::ICON), "extras:icons", vec!["Extras → Icons", "Choose the picture again"]),
            (format!(r"{} panorama/images/a.vtex_c: {}: C:\files\a.png (it replaces panorama/images/a.vtex_c). No.", row_names::ICON, deadlock_components::icons::PICTURE_NOT_READABLE), "extras:icons", vec!["Extras → Icons", "PNG or JPEG"]),
            (format!(r"{} panorama/images/a.vtex_c: The replacement picture C:\files\a.png (it replaces panorama/images/a.vtex_c) could not be used: C:\files\a.png: The system cannot find the file specified. (os error 2)", row_names::ITEM_ICON), "extras:items", vec!["Extras → Items", "Choose the picture again"]),
            (gone_name(), "select:name", vec!["Select screen", "Name picture", "Put the file back", "choose it again", "remove"]),
            (r"The replacement picture C:\files\a.png (it replaces panorama/images/a.vtex_c) could not be used: C:\files\a.png: The system cannot find the file specified. (os error 2)".into(), "extras", vec!["Extras → Icons", "Choose the picture again"]),
            // The row's file is gone from the disk.
            (format!(r"Sound {sound}: C:\files\snd.wav: The system cannot find the file specified. (os error 2)"), "extras:audio", vec!["Replaced only", "Put the file back", "choose it again", "remove the replacement"]),
            (r"Effect particles/a.vpcf_c: C:\files\a.vpcf_c: The system cannot find the path specified. (os error 3)".into(), "extras:effects:replace", vec!["Replace a file", "Put the file back"]),
            (format!(r"Animation {clip}: C:\files\a.vnmclip_c: The system cannot find the file specified. (os error 2)"), "motion", vec!["Motion page", "Menu animations", "Put the file back"]),
            // A clip that must be made again; an animation of a menu screen is on another page.
            (format!("Animation {clip}: {}", deadlock_preparation::clip_making::NOT_MADE), "motion", vec!["Motion page", "Menu animations", "make the clip again"]),
            (format!("Animation models/heroes/a/ui_hero_info.vnmclip_c: {}", deadlock_preparation::clip_making::NOT_MADE), "select:pose", vec!["Motion page", "Menu animations", "make the clip again"]),
            (format!("Animation models/heroes/a/shop_ui_idle.vnmclip_c: {no_file}"), "motion:others", vec!["Other saved rows"]),
            (format!("Animation ui_hero_info.glb: {no_destination}"), "motion:others", vec!["Other saved rows"]),
            (format!("Animation models/heroes/a/ui_hero_info.vnmclip_c: {}", deadlock_components::hero_clips::TARGET_ADDITIVE), "select:pose", vec!["Menu animations", "compiled clip file"]),
            (format!("Animation models/heroes/a/ui_hero_info.vnmclip_c: {}", deadlock_preparation::clip_making::SCALED), "select:pose", vec!["Menu animations", "compiled clip file"]),
            (format!("Animation models/heroes/a/ui_hero_info.vnmclip_c: {}", deadlock_project::made_clip::BAD_WAY), "select:pose", vec!["Menu animations", "Choose again how the clip plays"]),
            ("Animation models/heroes/a/ui_hero_info.vnmclip_c: Your pose can be moved at most 48 in higher or lower.".into(), "select:pose", vec!["Menu animations", "Higher or lower"]),
            (format!("Animation models/heroes/a/ui_hero_info.vnmclip_c: {}", deadlock_components::made_clips::WAYS_OFF), "select:pose", vec!["Menu animations", "Remove the choice"]),
        ] {
            let found = help_of(message.clone());
            let steps = found.steps.join(" ");
            assert!(words.iter().all(|w| steps.contains(w)), "{message}: {steps}");
            assert_eq!(found.action.map(|a| a.page).as_deref(), Some(page), "{message}");
        }
        assert_eq!(help_of(gone_name()).action.unwrap().label, SELECT_SCREEN);
        // The sentences are the program's own, and the pages have every name of the steps.
        let source = [include_str!("../crates/deadlock-components/src/service.rs"), include_str!("../crates/deadlock-components/src/icons.rs"), include_str!("../crates/deadlock-components/src/resources.rs")].concat();
        for own in [no_file, no_destination, "Choose an image discovered for the selected hero", "Select a discovered effects target for the current hero", "Select a discovered audio target for the current hero", "This game asset changed since selection (a game update). Open Extras, click Reload assets, then click Keep my replacement, or remove it.", "The game image changed after selection (a game update). Open Extras, click Reload assets, then click Keep my replacement, or remove it.", deadlock_components::icons::SELECT_SCREEN_CHANGED] {
            assert!(source.contains(own), "{own}");
        }
        let extras = include_str!("../../src/extras/ExtrasPage.tsx");
        for name in ["Changed ({count})", "Choose destination", "Remove replacement", "Remove silence", "Reload assets"] {
            assert!(extras.contains(&format!("t(\"{name}\"")), "Extras has no {name}");
        }
        let kept = include_str!("../../src/extras/GameChanged.tsx");
        for name in ["Keep my replacement", "Keep my color"] {
            assert!(kept.contains(&format!("t(\"{name}\")")), "{name}");
        }
        assert!(include_str!("../../src/extras/models.ts").contains("m(\"Changed by a game update\")"));
        assert!(include_str!("../../src/extras/Items.tsx").contains("t(\"Changed only\")"));
        assert!(include_str!("../../src/extras/ColorEditor.tsx").contains("t(\"Remove color\")"));
        assert!(include_str!("../../src/extras/Sounds.tsx").contains("t(\"Replaced only\")"));
        assert!(include_str!("../../src/extras/Effects.tsx").contains("t(\"Replace a file\")"));
        assert!(include_str!("../../src/motion/MotionPage.tsx").contains("t('Other saved rows')"));
        assert!(include_str!("../../src/selectscreen/SelectScreenPage.tsx").contains("t('Menu animations')"));
    }
    /// The steps for an ability object name the buttons the Objects page has.
    #[test]
    fn the_steps_for_an_ability_object_name_buttons_of_its_page() {
        let page = include_str!("../../src/extras/Objects.tsx");
        for name in ["Show this object", "Prepare it again", "Change file…", "Choose file…", "Remove"] {
            assert!(page.contains(&format!("t(\"{name}\")")), "Objects has no {name}");
        }
        for message in [deadlock_preparation::ability_object::NOT_PREPARED, deadlock_preparation::ability_object::UNSUPPORTED_FILE, deadlock_components::ability_objects::EMPTY_ROW] {
            assert!(!help("validation", message, "").unwrap().steps.iter().any(|step| step.contains("click Prepare.")), "{message}");
        }
    }
    /// The panel has Prepare it again only for a file that is there and is not the prepared one, and only
    /// once the object's view was asked for (Show this object): each button is named for its own case.
    #[test]
    fn the_steps_for_an_unprepared_object_name_each_button_for_its_case() {
        let page = include_str!("../../src/extras/Objects.tsx");
        assert!(page.contains("!preparing && unprepared && !gone && row?.source") && include_str!("../../src/extras/goneFiles.ts").contains("\"File not found\""));
        let steps = help("validation", deadlock_preparation::ability_object::NOT_PREPARED, "").unwrap().steps;
        let naming = |name: &str| steps.iter().filter(|s| s.contains(name)).collect::<Vec<_>>();
        let (gone, changed) = (naming("Change file…"), naming("Prepare it again"));
        assert!(gone.len() == 1 && gone[0].starts_with("If it says File not found") && !gone[0].contains("Prepare it again"), "{steps:?}");
        assert!(changed.len() == 1 && changed[0].starts_with("If your file is there but") && changed == naming("Show this object"), "{steps:?}");
    }
    /// A clip that is not the hero's is under Other saved rows of the Motion page, whatever its name:
    /// no list shows it, that of the Select screen page neither.
    #[test]
    fn an_animation_that_is_not_the_heros_leads_to_other_saved_rows() {
        let sentence = "Choose an animation belonging to the selected hero";
        assert_eq!(include_str!("../crates/deadlock-components/src/motion.rs").matches(sentence).count(), 3);
        for clip in ["models/heroes/a/run.vnmclip_c", "models/heroes/a/ui_hero_info.vnmclip_c"] {
            for message in [format!("{sentence}: {clip}"), format!("Animation {clip}: {sentence}: {clip}")] {
                let found = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone())).help.unwrap_or_else(|| panic!("no help for {message}"));
                let steps = found.steps.join(" ");
                assert!(["Expert", "Other saved rows", "Remove", "game destination"].iter().all(|word| steps.contains(word)), "{message}: {steps}");
                assert_eq!(found.action, Some(HelpAction { label: "Open Motion".into(), page: "motion:others".into() }), "{message}");
            }
        }
    }
    /// The steps for the roster picture and an ability's picture speak of the Select screen page only,
    /// besides reading the assets again; every other row keeps the steps that name its own tab.
    #[test]
    fn the_steps_for_a_picture_of_the_select_screen_name_no_other_place() {
        use deadlock_components::{icons, row_names};
        let page = include_str!("../../src/selectscreen/SelectScreenPage.tsx");
        for part in ["Roster picture", "Ability pictures"] {
            assert!(FIND_ON_SELECT_SCREEN.contains(part) && page.contains(&format!("'{part}'")), "{part}");
        }
        let gone = r"The replacement picture C:\files\a.png (it replaces panorama/images/a.vtex_c) could not be used: C:\files\a.png: The system cannot find the file specified. (os error 2)";
        let unreadable = format!(r"{}: C:\files\a.png (it replaces panorama/images/a.vtex_c). No.", icons::PICTURE_NOT_READABLE);
        let changed = icons::SELECT_SCREEN_CHANGED;
        for reason in [changed, gone, unreadable.as_str(), "Add a source file for each enabled character replacement, or remove its empty row."] {
            let steps = |kind: &str| help("validation", &format!("{kind} panorama/images/a.vtex_c: {reason}"), "").unwrap_or_else(|| panic!("no help for {kind}: {reason}")).steps;
            for kind in [row_names::ROSTER, row_names::ABILITY] {
                let steps = steps(kind);
                assert!(steps.contains(&FIND_ON_SELECT_SCREEN.to_string()), "{kind}: {steps:?}");
                for other in ["Icons", "Sounds", "Effects", "Items", "silence"] {
                    assert!(!steps.iter().any(|step| step.contains(other)), "{kind}: {other} in {steps:?}");
                }
            }
            assert!(!steps(row_names::ICON).contains(&FIND_ON_SELECT_SCREEN.to_string()), "{reason}");
        }
    }
    /// The name of a row in front of a sentence changes the help only to that of the row itself:
    /// every sentence of the crates that check a row, alone and behind each kind's name.
    #[test]
    fn the_name_of_a_row_in_front_of_a_sentence_keeps_its_help() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("crates");
        let mut sentences = std::collections::BTreeSet::new();
        for folder in ["deadlock-components", "deadlock-preparation", "deadlock-project"] {
            let mut folders = vec![root.join(folder).join("src")];
            let mut files = vec![];
            while let Some(folder) = folders.pop() {
                for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
                    if path.is_dir() { folders.push(path) } else if path.extension().is_some_and(|x| x == "rs") { files.push(path) }
                }
            }
            for file in files {
                for line in std::fs::read_to_string(file).unwrap().lines().filter(|line| !line.trim_start().starts_with("//")) {
                    let line = line.replace("\\\"", "'");
                    sentences.extend(line.split('"').skip(1).step_by(2).filter(|text| text.len() > 15 && text.contains(' ') && !text.contains("\\n")).map(str::to_string));
                }
            }
        }
        // The system's own words about a file, as a row's file is refused.
        sentences.extend([r"C:\files\own.png: The system cannot find the file specified. (os error 2)", r"C:\files\own.png: Access is denied. (os error 5)", r"C:\files\own.png: The process cannot access the file because it is being used by another process. (os error 32)", "There is not enough space on the disk. (os error 112)"].map(String::from));
        assert!(sentences.len() > 1000 && sentences.iter().any(|s| s.starts_with("Add a source file for each enabled")) && sentences.contains(deadlock_preparation::clip_making::NOT_MADE), "{}", sentences.len());
        let rule = |message: &str| rule_for(&format!("{message}\nIntegrity check failed: {message}").to_lowercase());
        let mut faults = vec![];
        for sentence in &sentences {
            let alone = rule(sentence);
            for kind in deadlock_components::row_names::KINDS {
                let name = match kind { "Animation" => "models/heroes/a/idle.vnmclip_c", "Sound" => "sounds/heroes/a/fire.vsnd_c", "Effect" => "particles/heroes/a/trail.vpcf_c", "Object" => "models/abilities/a.vmdl", _ => "panorama/images/heroes/a.vtex_c" };
                let named = rule(&format!("{kind} {name}: {sentence}"));
                let own = named.is_some_and(|r| r.all.contains(&format!("integrity check failed: {} ", kind.to_lowercase()).as_str()));
                if !own && named.map(std::ptr::from_ref) != alone.map(std::ptr::from_ref) {
                    faults.push(format!("{kind}: {sentence}\n  alone: {:?}\n  named: {:?}", alone.map(|r| r.cause), named.map(|r| r.cause)));
                }
            }
        }
        assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
    }
    /// A clip is listed on the Motion page or, for a menu screen, on the Select screen page: a refusal of one names both.
    #[test]
    fn a_refusal_of_a_clip_names_both_pages_that_list_clips() {
        use deadlock_components::{hero_clips as taken, made_clips as made, motion};
        for sentence in [
            taken::NO_SOURCE_HERO, taken::NO_SOURCE_CLIP, taken::WAYS_OFF, taken::TURN_OFF, made::WAYS_OFF, made::HEIGHT_OFF, made::HEIGHT_NOT_HELD,
            motion::UNSUPPORTED_SOURCE, deadlock_project::made_clip::BAD_WAY, deadlock_preparation::clip_making::NOT_MADE,
        ] {
            assert!(sentence.contains("on the Motion page, or on the Select screen page for an animation of a menu screen"), "{sentence}");
        }
    }
    /// The title of a refusal that names its row is in Chinese with the name as it is.
    #[test]
    fn a_title_that_names_its_row_carries_its_chinese() {
        let not_made = deadlock_preparation::clip_making::NOT_MADE;
        // The clip may be listed on either page.
        assert!(not_made.contains("Motion page") && not_made.contains("Select screen page"), "{not_made}");
        let error = crate::app::AppError::from(deadlock_core::CoreError::Integrity(format!("Animation models/a.vnmclip_c: {not_made}")));
        assert_eq!(error.translations[CHINESE].message.as_deref(), Some(format!("动画 models/a.vnmclip_c：{}", in_chinese(not_made).unwrap()).as_str()));
        assert_eq!(error.message, format!("Animation models/a.vnmclip_c: {not_made}"));
        // A reason that comes in English keeps its whole title.
        assert_eq!(translations("Sound a.vsnd_c: Something else.", None), BTreeMap::new());
    }
    /// A numbered file of the game that is missing or held: the update, not the paths in Settings.
    #[test]
    fn a_game_file_that_cannot_be_read_leads_to_the_update() {
        for details in [
            r"G:\Deadlock\pak01_010.vpk: The system cannot find the file specified. (os error 2)",
            r"G:\Deadlock\pak01_010.vpk: The process cannot access the file because it is being used by another process. (os error 32)",
            // A reason that was given because the file could not be read.
            deadlock_components::name_pictures::NO_NAME,
        ] {
            let found = help("validation", crate::catalogs::EFFECTS_UNREAD, details).unwrap();
            assert!(found.steps[0].contains("Steam has finished updating"), "{found:?}");
            assert!(found.action.is_none(), "it is said on every page: {found:?}");
        }
    }
    /// A new user's empty settings, as Test my setup's first step reports
    /// them, and the model compiler messages: the fix is in Settings
    /// (Reduced CSDK 13), not on the model toolset page.
    #[test]
    fn missing_model_compiler_help_leads_to_csdk_13_in_settings() {
        let empty = deadlock_project::Settings::default();
        let step = crate::setup_test::path_step(&empty, &deadlock_tools::setup_checks::field_checks(&empty));
        let error = step.error.expect("empty settings fail the path step");
        assert!(error.details.contains(deadlock_tools::toolchain::MODEL_TOOLSET_NOT_SET), "{}", error.details);
        let paths = error.help.expect("help for wrong paths");
        // Settings calls the button Check paths; the new-user setup calls it Save and check tools.
        assert!(paths.steps.last().unwrap().starts_with("Click Check paths (in the new-user setup: Save and check tools)"), "{:?}", paths.steps);
        assert_eq!(paths.action.map(|a| a.page).as_deref(), Some("settings"));
        let model = help("validation", deadlock_tools::toolchain::MODEL_TOOLSET_NOT_SET, "").unwrap();
        assert_eq!(model.action.as_ref().map(|a| (a.label.as_str(), a.page.as_str())), Some(("Open Settings", "settings")));
        assert!(model.steps[0].contains("Reduced CSDK 13") && model.steps.last().unwrap().starts_with("Only if you keep a model toolset"), "{model:?}");
        // The rule about an incompatible downloaded toolset keeps its page.
        assert_eq!(page("Load error: Failed to load document kv3 data: No valid format conversion from 'dmb_modeldoc_probe' to 'modeldoc41'").as_deref(), Some("setup"));
    }
    /// Hero colors refusals, as the build reports them.
    #[test]
    fn hero_color_refusals_point_to_extras() {
        for (message, cause) in [
            ("Hero colors change the game's own model. Turn off Include replacement model and textures in Extras → Build options, or recolor your replacement model in Appearance → Surface changes.", "cannot be combined"),
            ("metal is also used by 1 other game model (crate.vmdl). Turn on Recolor everywhere it is used, or choose another material.", "changes that model too"),
            ("The game material hazev2 changed since you chose it (a game update). Open Extras, click Reload assets, check the color and click Keep my color, or remove it.", "game update"),
            ("models/other/materials/x.vmat_c is not one of this hero's materials. Load character assets again and choose a material from the list.", "game update"),
            ("odd uses the environment_blend.vfx shader. Hero colors support pbr.vfx materials only.", "does not have the color setting"),
            ("plain has no saturation or brightness setting. Use Tint instead.", "does not have the color setting"),
            ("x could not be read as a compiled material: Unsupported or malformed KV3: unconsumed KV3 values; refusing lossy conversion", "does not have the color setting"),
        ] {
            // Integrity errors reach the page as validation errors with the full text as details.
            let found = help("validation", message, &format!("Integrity check failed: {message}")).unwrap();
            assert!(found.cause.contains(cause), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, "extras", "{message}");
        }
        for (message, cause, page) in [
            ("The color ranges of hazev2 select none of its base color. Widen a range, or pick a color from the preview.", "match none", "extras"),
            ("Color ranges cannot change hazev2: Color ranges need a BC7 base-color texture; this one is DXT5.", "cannot rewrite", "extras"),
            ("hazev2 has no base-color texture, so color ranges cannot change it.", "cannot rewrite", "extras"),
            ("The game texture of hazev2 changed (a game update). Build again.", "game update", "build"),
        ] {
            let found = help("validation", message, &format!("Integrity check failed: {message}")).unwrap();
            assert!(found.cause.contains(cause), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
        // Color ranges that give a new color or change one part: the messages as the build writes them.
        use deadlock_project::{color_parts, color_ranges};
        for (message, cause, page) in [
            (format!("hazev2: {}", color_ranges::SET_COLOUR_OFF), "switched off", "extras"),
            (format!("hazev2: {}", color_ranges::PART_ONLY_OFF), "switched off", "extras"),
            (format!("hazev2: Color range 1: {}", color_parts::PART_LOST), "not on any part", "extras"),
            (format!("hazev2: {} The hero's decompiled model could not be read.", color_parts::NO_PARTS), "could not read", "extras"),
            (format!("models/hero/materials/body.vmat {}", deadlock_materials::color_adjust::PART_NEEDS_IMAGE), "plain base color", "extras"),
            (deadlock_components::materials::PARTS_MODEL_CHANGED.to_owned(), "game update", "build"),
            (format!("Range {}", color_ranges::GIVEN_COLOUR_PAIR), "half of a new color", "extras"),
        ] {
            let found = help("validation", &message, &format!("Integrity check failed: {message}")).unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.cause.contains(cause), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, page, "{message}");
        }
        // The replacement-model refusal keeps its plain message.
        assert!(help("validation", "Include a replacement model to use Appearance, Equipment or a static facial expression. To recolor the hero's own model instead, use Extras → Colors.", "").is_none());
    }
    /// Source 2 Viewer exiting with code 2 (a truncated hero model, November 14,
    /// 2026): the end of a hero decompile's output no longer says "decompiled".
    #[test]
    fn a_source_2_viewer_run_with_failed_files_gets_decompiler_help() {
        let details = "Tool C:\\Tools\\Source2Viewer\\Source2Viewer-CLI.exe failed (exit code 2).\nstdout:\n\t-- Block: RED2  Size: 8573   bytes [Offset: 5020432]\n\t-- Block: DATA  Size: 35106  bytes [Offset: 5029008]\n--- Wrote 0 files\n2 file(s) failed to process, see \"C:\\Users\\me\\AppData\\Local\\Temp\\exceptions.txt\".\n\nstderr:\nFound \"Deadlock\" from \"D:\\Deadlock\\game\\citadel\\gameinfo.gi\"\nFull stdout: C:\\w\\logs\\1.stdout\nFull stderr: C:\\w\\logs\\1.stderr";
        let help = help("tool", "External tool failed", details).unwrap();
        assert!(help.cause.starts_with("Source 2 Viewer could not decompile") && help.steps[1].contains("exceptions.txt"), "{help:?}");
        assert_eq!(help.action.map(|a| a.page).as_deref(), Some("settings"));
    }
    /// The hero's 3D view (Extras → Colors) and Analyze need the hero's sources:
    /// without Source 2 Viewer CLI they cannot be extracted, which is not a
    /// file that failed to read.
    #[test]
    fn hero_sources_that_cannot_be_extracted_point_to_settings() {
        // The errors as `ensure_base` and `decompile_from_archive` raise them.
        for message in ["Select Source2Viewer CLI in Settings.", "Auto-decompile is disabled and this hero has no cached original sources."] {
            let error = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.into()));
            let found = error.help.expect("help");
            assert!(found.cause.starts_with("The hero's own game files have not been extracted"), "{found:?}");
            assert_eq!(found.action.unwrap().page, "settings");
        }
    }
    /// MMD models: the messages mmd_source.py and source.rs write, with the
    /// phrases read from mmd_source.py so rewording one breaks this test.
    #[test]
    fn mmd_model_failures_get_add_on_help() {
        const SCRIPT: &str = include_str!("../crates/deadlock-preparation/resources/blender/mmd_source.py");
        let phrase = |name: &str| -> String {
            let line = SCRIPT.lines().find(|l| l.starts_with(&format!("{name} = '"))).unwrap_or_else(|| panic!("{name} in mmd_source.py"));
            line.split('\'').nth(1).unwrap().replace("{version}", "5.3")
        };
        // The add-on is missing for the Blender in Settings (the real message from a 5.3 run).
        let missing = format!("{}, the Blender set in Settings. .pmx and .pmd files are imported with this Blender add-on. In Blender 5.3, open Edit > Preferences > Get Extensions, search for MMD Tools and click Install, then prepare again. The MMD Tools page explains the installation: {}", phrase("MISSING"), phrase("PAGE"));
        assert!(missing.ends_with("https://extensions.blender.org/add-ons/mmd-tools/"), "{missing}");
        let found = help("validation", &missing, "").unwrap();
        assert!(found.cause.contains("MMD Tools add-on") && found.steps[1].contains("Get Extensions") && found.steps[2].contains("Install"), "{found:?}");
        assert!(found.steps[2].contains(&phrase("PAGE")), "{found:?}");
        assert!(found.steps[0].contains("same version"), "{found:?}");
        assert_eq!(found.action.unwrap().page, "settings");
        // Installed, but failing to load.
        let broken = format!("{} (No module named 'opencc'). Update or reinstall MMD Tools in Blender 5.3 (Edit > Preferences > Get Extensions), then prepare again.", phrase("NOT_ENABLED"));
        let found = help("validation", &broken, "").unwrap();
        assert!(found.cause.contains("failed to load"), "{found:?}");
        assert_eq!(found.action.unwrap().page, "logs");
        // A damaged model file.
        let unread = format!("{} model.pmx: the file ends early or is damaged (unpack requires a buffer of 4 bytes). Check that the file opens in MikuMikuDance or PMX Editor, or import it in Blender with MMD Tools and choose the saved .blend file instead.", phrase("NOT_READ"));
        let found = help("validation", &unread, "").unwrap();
        assert!(found.cause.contains("could not read"), "{found:?}");
        assert_eq!(found.action.unwrap().page, "project");
        // The model's own path too long for Blender (source.rs), not the copy rule.
        let long = help("validation", r"The model file D:\m\a.pmx is too long for Blender: its path is 270 characters, and Blender can only open paths shorter than 260. Move the model's folder to a shorter path, for example C:\Models.", "").unwrap();
        assert!(long.cause.contains("Blender copy") && long.steps[0].contains("move its folder"), "{long:?}");
    }
    /// Preparing a model without a skeleton whose shape gives no joints: Blender
    /// stops with estimate_landmarks' message (phrases read from algorithms.py, so
    /// rewording one breaks this test). The help names a missing skeleton.
    #[test]
    fn joints_not_found_from_the_shape_point_to_a_missing_skeleton() {
        const SCRIPT: &str = include_str!("../crates/deadlock-preparation/resources/blender/algorithms.py");
        let body = SCRIPT.split("def estimate_landmarks").nth(1).expect("estimate_landmarks in algorithms.py");
        let body = body.split("\ndef ").next().unwrap();
        let messages: Vec<&str> = body.split("Refused('").skip(1).map(|rest| rest.split('\'').next().unwrap()).collect();
        assert_eq!(messages.len(), 7, "{messages:?}");
        for message in messages {
            // As a Blender failure reaches the page: the tool error with the traceback's last line.
            let details = format!("Tool C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe failed (exit code 23).\nstdout:\nBlender quit\nstderr:\nTraceback (most recent call last):\n  File \"worker.py\", line 599, in prepare\nValueError: {message}\n\nFull stdout: C:\\w\\logs\\1.stdout\nFull stderr: C:\\w\\logs\\1.stderr");
            let found = help("tool", "External tool failed", &details).unwrap_or_else(|| panic!("no help for {message}"));
            assert!(found.cause.contains("without a skeleton (armature)"), "{message}: {found:?}");
            assert!(found.steps[0].contains("no skeleton") && found.steps[0].contains("FBX"), "{message}: {found:?}");
            assert_eq!(found.action.unwrap().page, "prepare", "{message}");
        }
        // The other Unsupported messages of preparation keep their own help.
        let rigs = help("tool", "External tool failed", "Tool blender.exe failed (exit code 23).\nValueError: Unsupported: multiple armatures affect the same character mesh. Body").unwrap();
        assert!(rigs.cause.starts_with("Blender stopped"), "{rigs:?}");
    }
    /// A backslash lost in editing once left a backspace byte in an example path
    /// ("Blender 5.2" + 0x08 + "lender.exe"); no help text may hold a control character.
    #[test]
    fn help_texts_hold_no_control_characters() {
        let texts = RULES.iter().flat_map(|r| {
            [r.cause].into_iter().chain(r.steps.iter().copied()).chain(r.action.into_iter().flat_map(|(label, page)| [label, page]))
        });
        for text in texts.chain(MODEL_TOOLSET_STEPS.iter().copied()).chain(GENERIC_TOOL.iter().copied()).chain(GENERIC.iter().copied()) {
            assert!(!text.chars().any(char::is_control), "control character in help text: {text:?}");
        }
        let blender = help("validation", "Blender is not configured", "").unwrap();
        assert!(blender.steps.iter().any(|s| s.contains(r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe")), "{blender:?}");
    }

    /// A path too long for Blender: its help fits what was refused, whatever the sentence in the details says.
    #[test]
    fn a_path_too_long_for_blender_is_helped_by_what_was_chosen() {
        use deadlock_preparation::source::{Chosen, OBJECT_FILE, OBJECT_USED};
        let old = "The model file D:\\m\\hero.fbx is too long for Blender once copied into the workspace: its path there would be 261 characters, and Blender can only open paths shorter than 260.";
        let kinds = [Chosen::Model, Chosen::Gun, Chosen::Garment, Chosen::Prop(2)].map(|chosen| (chosen.file(), chosen.used()));
        let places = ["on Character & model", "on the Gun tab", "Additional garment", "Attached props", "in Extras → Objects"];
        for ((file, used), place) in kinds.into_iter().chain([(OBJECT_FILE.into(), OBJECT_USED.into())]).zip(places) {
            for what in [file, used] {
                let message = format!("The path of {what} (hero.fbx) is too long for Blender: it would have 261 characters in the workspace, and Blender opens only paths shorter than 260.");
                let found = help("validation", &message, &format!("Integrity check failed: {message}\n{old}")).unwrap();
                assert_eq!(found.action.as_ref().unwrap().page, "settings", "{message}");
                assert!(found.steps[0].contains("shorter Workspace folder"), "{found:?}");
                for other in places { assert_eq!(found.steps[1].contains(other), other == place, "{message}: {found:?}"); }
                assert_eq!(found.cause.contains("your model") || found.steps.iter().any(|step| step.contains("your model")), place == places[0], "{found:?}");
                let shown = translations(&message, Some(&found)).remove(CHINESE).unwrap().help.unwrap();
                assert!(!shown.cause.is_ascii() && shown.steps.iter().all(|step| !step.is_ascii()), "{shown:?}");
            }
        }
    }
    /// An MMD file has to move; a shorter Workspace folder changes nothing.
    #[test]
    fn an_mmd_file_on_a_long_path_is_helped_by_where_it_was_chosen() {
        use deadlock_preparation::source::Chosen;
        for (chosen, page) in [(Chosen::Model, "project"), (Chosen::Gun, "prepare:weapon"), (Chosen::Garment, "physics:cloth"), (Chosen::Prop(2), "appearance:accessories")] {
            let message = format!("The path of {} (gun.pmx) is too long for Blender: it has 260 characters, and Blender opens only paths shorter than 260.", chosen.file());
            let found = help("validation", &message, "The model file D:\\m\\gun.pmx is too long for Blender: its path is 260 characters. Choose a shorter Workspace folder in Settings.").unwrap();
            assert_eq!(found.action.as_ref().unwrap().page, page);
            assert!(found.steps[0].starts_with("Move the folder") && !found.steps.iter().any(|step| step.contains("Workspace")), "{found:?}");
            assert!(translations(&message, Some(&found))[CHINESE].help.as_ref().unwrap().steps.iter().all(|step| !step.is_ascii()));
        }
    }
    /// Its help also stands where only the accepted Blender file was to be opened in Blender (Prepare model).
    #[test]
    fn the_help_for_a_wrong_blender_is_true_where_no_file_is_read() {
        let help = help("validation", crate::preparation::BLENDER_NOT_STARTED, "").unwrap();
        assert!(!help.cause.contains("read") && help.cause.contains("Settings names as Blender"), "{help:?}");
    }
    /// Every English piece of help the rules can show: causes (not the `@line:` ones, which
    /// are the message's own words), steps, button labels and the help for any other error.
    fn help_pieces() -> Vec<&'static str> {
        let mut pieces: Vec<&'static str> = RULES
            .iter()
            .flat_map(|r| std::iter::once(r.cause).filter(|cause| !cause.starts_with(LINE_CAUSE)).chain(r.steps.iter().copied()).chain(r.action.map(|(label, _)| label)))
            .collect();
        pieces.extend(GENERIC_TOOL.iter().chain(GENERIC).copied());
        pieces.extend(SELECT_SCREEN_STEPS.iter().map(|(_, own)| *own));
        pieces.extend(["An external tool stopped with an error.", "Something unexpected went wrong.", "Open Logs"]);
        for kind in ["tool", "internal"] {
            let generic = help(kind, "", "").unwrap();
            assert!(pieces.contains(&generic.cause.as_str()), "the help for any other {kind} error is not listed here: {}", generic.cause);
        }
        pieces
    }
    /// The fixed titles of the app's errors: every `AppError::new` / `io` / `validation` / `step_failed`
    /// in this crate whose title is written where it is called, and the named titles.
    fn fixed_titles() -> Vec<String> {
        let mut titles: Vec<String> = [
            crate::app::PROJECT_NOT_FOUND, crate::app::PROJECT_UNREADABLE, crate::app::PROJECT_NOT_A_PROJECT, crate::app::PROJECT_NOT_ACCEPTED,
            crate::app::MODEL_UNREADABLE, crate::app::MODEL_TOO_LARGE, crate::app::MODEL_CHANGED, crate::app::DMX_UNREADABLE, crate::app::GLTF_UNREADABLE,
            crate::catalogs::EFFECTS_GAME_CHANGED, crate::catalogs::EFFECTS_NOT_LOADED, crate::catalogs::EFFECTS_UNREAD, crate::clips::CLIPS_NO_GAME, crate::hero_tags::TAGS_NO_GAME,
            crate::items::ITEMS_NO_GAME, crate::items::ITEMS_NOT_LOADED, crate::items::ITEMS_GAME_CHANGED,
            deadlock_components::map_pictures::MAP_NO_GAME, deadlock_components::map_pictures::MAP_TEXTURES_OFF,
            deadlock_components::map_pictures::SHEET_CHANGED, deadlock_components::map_pictures::UNKNOWN_PICTURE,
            crate::made_clips::MADE_NOT_A_ROW, crate::made_clips::MADE_NO_BLENDER, crate::taken_clips::TAKEN_NOT_A_ROW, crate::name_trace::NOT_OPENED,
            crate::objects::OBJECTS_NO_GAME, crate::objects::OBJECTS_NO_BLENDER, crate::preparation::BLENDER_NOT_STARTED, crate::preparation::NOT_BLENDER,
            deadlock_components::motion::UNSUPPORTED_SOURCE, deadlock_components::effect_trees::TREE_UNKNOWN, deadlock_components::ability_objects::NOT_OFFERED,
            deadlock_preparation::clip_making::ONLY_ANIMATION_FILES, deadlock_preparation::clip_making::NOT_MADE, deadlock_preparation::clip_making::SOURCE_MISSING,
            deadlock_preparation::ability_object::UNSUPPORTED_FILE, deadlock_preparation::ability_object::NOT_PREPARED,
            deadlock_components::unread::GAME_ARCHIVE, deadlock_components::unread::INSTALLED_ARCHIVE,
            // Prepare, Analyze and Build show the project's own refusal as the title.
            deadlock_project::PROJECT_NAME_RULE,
            // Chosen in `From<CoreError>` (app.rs).
            "Operation cancelled", "Resource compiler failed", "External tool failed", "Validation failed", "Operation could not be completed",
        ]
        .map(str::to_string)
        .to_vec();
        titles.extend(deadlock_components::row_names::KINDS.map(row_title));
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || name.ends_with("_tests.rs") { continue; }
            let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            for call in ["AppError::new(", "AppError::io(", "AppError::validation(", "AppError::step_failed(", "blender_step_failed("] {
                for (at, _) in text.match_indices(call) {
                    let mut rest = text[at + call.len()..].trim_start();
                    // `new` names the kind first.
                    if call == "AppError::new(" { rest = rest[rest.find(',').unwrap() + 1..].trim_start(); }
                    if let Some(title) = rest.strip_prefix('"') {
                        titles.push(title[..title.find('"').unwrap()].to_string());
                    }
                }
            }
        }
        assert!(titles.len() > 200, "the titles were not found: {}", titles.len());
        titles
    }
    /// A material's picture that is not a picture: the texture step's own message, as Build mod shows it.
    #[test]
    fn a_material_picture_that_cannot_be_read_opens_the_materials() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("not_a_picture.png"), "plain text, not a picture").unwrap();
        std::fs::write(temp.path().join("m.vmat"), "TextureColor1 \"not_a_picture.png\"").unwrap();
        let failure = deadlock_materials::normalize_staged_textures(temp.path(), &["m.vmat".into()], &deadlock_core::CancellationToken::new()).unwrap_err();
        let message = failure.to_string();
        assert!(message.contains("Cannot prepare texture not_a_picture.png: Format error decoding Png"), "{message}");
        for text in [message.clone(), format!("Build failed: {message}")] {
            let help = help("validation", &text, "").unwrap_or_else(|| panic!("no help for {text}"));
            assert!(help.cause.starts_with("A picture chosen for a material cannot be read as a picture"), "{text}: {help:?}");
            assert!(help.steps.iter().any(|s| s.contains("Appearance & weapons → Materials")), "{help:?}");
            assert!(help.steps.iter().any(|s| s.contains("Choose another picture")), "{help:?}");
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("appearance"));
        }
        let found = help("validation", &message, "").unwrap();
        let zh = translations(&message, Some(&found));
        assert!(zh.get(CHINESE).and_then(|s| s.help.as_ref()).is_some_and(|h| h.cause.contains("图片") && h.steps.iter().all(|s| !s.is_ascii())), "{zh:?}");
        // The step's other stops are not about a picture that cannot be read.
        for other in ["Cannot prepare texture a.png: power-of-two conversion exceeds the bounded texture memory budget; reduce its resolution",
                      "Cannot prepare texture a.png: staged texture changed during conversion"] {
            assert!(!help("validation", other, "").is_some_and(|h| h.cause.starts_with("A picture chosen")), "{other}");
        }
    }
    /// A reference preset on another hero's project: Analyze's stop in secondary.rs.
    #[test]
    fn a_reference_preset_on_another_hero_says_to_choose_automatic() {
        let message = "The reference presets require the Haze conversion. Use Automatic for another hero.";
        assert!(include_str!("../crates/deadlock-cloth-authoring/src/secondary.rs").contains(message), "secondary.rs words the stop otherwise");
        for text in [message.to_string(), format!("Analyze failed: {message}")] {
            let help = help("validation", &text, "").unwrap_or_else(|| panic!("no help for {text}"));
            assert!(help.cause.contains("was made for one conversion") && help.cause.contains("cannot be used on this hero"), "{help:?}");
            assert!(help.steps[0].contains("choose Automatic"), "{help:?}");
            assert_eq!(help.steps.last().map(String::as_str), Some("Click Analyze project again."));
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("physics"));
            let zh = translations(&text, Some(&help));
            assert!(zh.get(CHINESE).and_then(|s| s.help.as_ref()).is_some_and(|h| h.cause.contains("这位英雄") && h.steps.len() == 2), "{zh:?}");
        }
        // A copy built without the presets keeps its own help.
        let missing = help("validation", "The reference presets are not included in this build. Choose Automatic for the movement.", "").unwrap();
        assert!(missing.cause.starts_with("This copy of the app was built without the reference presets"), "{missing:?}");
    }
    /// A mod over one mod file's 2 GiB: the messages as the build makes them, before
    /// compiling, before packing, and the VPK writer's own last guard.
    #[test]
    fn a_mod_too_large_for_one_file_names_the_pictures_and_opens_the_materials() {
        use deadlock_materials::{least_compiled_bytes, PictureFloor, TextureFloor};
        let pictures: Vec<PictureFloor> = (0..80)
            .map(|i| PictureFloor {
                path: format!("models/x/textures/builder/{i:016x}.png"),
                parameter: "TextureColor1".into(),
                width: 8192,
                height: 8192,
                bytes: least_compiled_bytes("TextureColor1", 8192, 8192),
                materials: vec!["models/x/materials/body.vmat".into()],
            })
            .collect();
        let floor = TextureFloor { bytes: pictures.iter().map(|p| p.bytes).sum(), pictures };
        let early = deadlock_pipeline::mod_fit::before_compiling(&floor).unwrap();
        let temp = tempfile::tempdir().unwrap();
        for name in ["a.vtex_c", "b.vtex_c"] {
            std::fs::File::create(temp.path().join(name)).unwrap().set_len(1 << 30).unwrap();
        }
        let files = vec!["a.vtex_c".to_owned(), "b.vtex_c".to_owned()];
        let late = deadlock_pipeline::mod_fit::before_packing(temp.path(), &files, &deadlock_core::CancellationToken::new()).unwrap().unwrap();
        let writer = include_str!("../crates/deadlock-vpk/src/writer.rs");
        let guard = "Single-file VPK exceeds the supported 2 GiB limit. Reduce the payload; split archive writing is not implemented.";
        assert!(writer.contains(guard));
        for message in [early, late, guard.to_owned()] {
            let error = crate::app::AppError::from(deadlock_core::CoreError::Integrity(message.clone()));
            let help = error.help.unwrap_or_else(|| panic!("no help for {message}"));
            assert!(help.cause.starts_with("One mod file holds at most 2 GiB"), "{message}: {help:?}");
            assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("appearance"), "{message}");
            assert!(!help.steps.iter().any(|s| s.contains("the app makes") || s.contains("resize")), "the app resizes nothing: {help:?}");
        }
    }
    /// A new rule, step, button or fixed title cannot silently stay English in the Chinese
    /// interface: each has its Chinese, and the file holds nothing else.
    #[test]
    fn every_help_text_and_fixed_title_has_chinese() {
        let mut missing: Vec<String> = help_pieces().into_iter().map(str::to_string).chain(fixed_titles()).filter(|text| in_chinese(text).is_none_or(|zh| zh.trim().is_empty())).collect();
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "add the Chinese of these to troubleshooting.zh-CN.json: {missing:#?}");
        let used: std::collections::BTreeSet<String> = help_pieces().into_iter().map(str::to_string).chain(fixed_titles()).collect();
        let unused: Vec<&String> = chinese().keys().filter(|key| !used.contains(*key)).collect();
        assert!(unused.is_empty(), "troubleshooting.zh-CN.json holds texts no rule or title has (changed or removed English?): {unused:#?}");
    }
    /// What a text carries that no language changes: `{placeholders}`, numbers, file names and
    /// paths (written in Latin letters, the same in both languages).
    fn kept(text: &str) -> Vec<String> {
        // The one place a number is said another way: "16 million" is 1600 万 in Chinese.
        let text = text.replace("16 million", "16M").replace("1600 万", "16M").replace("64 megapixels", "64M").replace("6400 万", "64M");
        let mut kept = Vec::new();
        for token in text.split(|c: char| !c.is_ascii_graphic() || ",;()\"'".contains(c)) {
            let token = token.trim_end_matches(['.', ':', '!', '?']);
            let code = token.contains(['\\', '_', '{', '/']) || token.rsplit_once('.').is_some_and(|(head, ext)| !head.is_empty() && ext.starts_with(|c: char| c.is_ascii_alphabetic()) && !head.ends_with('.'));
            if code { kept.push(token.to_string()); }
            kept.extend(token.split(|c: char| !c.is_ascii_digit()).filter(|run| !run.is_empty()).map(|run| format!("#{run}")));
        }
        kept.sort();
        kept
    }
    #[test]
    fn chinese_keeps_placeholders_numbers_files_and_paths() {
        let different: Vec<String> = chinese().iter().filter(|(english, chinese)| kept(english) != kept(chinese)).map(|(english, chinese)| format!("{english}\n  {chinese}\n  {:?} / {:?}", kept(english), kept(chinese))).collect();
        assert!(different.is_empty(), "{}", different.join("\n"));
        assert_eq!(kept(r"Use C:\CSDK13 ({name}) and pak01_dir.vpk, slot 02 to 99, at 44.1 kHz."), kept(r"在 44.1 kHz 下使用 C:\CSDK13（{name}）和 pak01_dir.vpk，槽位 02 到 99。"));
        assert_ne!(kept("Slot 02 to 99."), kept("槽位 02 到 98。"));
        assert_ne!(kept("Choose blender.exe."), kept("选择 Blender。"));
        assert_ne!(kept("Fill in {name}."), kept("填写名称。"));
    }
    /// An error carries its title and help in Chinese beside the English, which stays as it was.
    #[test]
    fn an_error_carries_its_chinese_beside_the_english() {
        let error = crate::app::AppError::validation(crate::app::PROJECT_UNREADABLE, "The file is locked.");
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["message"], crate::app::PROJECT_UNREADABLE);
        assert_eq!(json["help"], serde_json::to_value(help("validation", crate::app::PROJECT_UNREADABLE, "The file is locked.")).unwrap());
        let chinese = &json["translations"][CHINESE];
        assert_eq!(chinese["message"], "无法读取项目文件");
        assert_eq!(chinese["help"]["steps"].as_array().unwrap().len(), error.help.as_ref().unwrap().steps.len());
        assert!(chinese["help"]["cause"].as_str().unwrap().starts_with("Windows 不允许"), "{chinese}");
        // A title built from the error's own words and no help: nothing to add, no field.
        let own = crate::app::AppError::validation("Choose C:\\x", "");
        assert!(serde_json::to_value(&own).unwrap().get("translations").is_none(), "{own:?}");
        // A tool's help is in Chinese while its title stays as it came.
        let tool = crate::app::AppError::new("tool", "Tool zz.exe failed", "");
        let shown = &tool.translations[CHINESE];
        assert_eq!(shown.message, None);
        assert_eq!(shown.help.as_ref().unwrap().action.as_ref().unwrap().page, "logs");
        // A cause that is the message's own sentence stays as it came.
        let own_cause = Help { cause: "The mesh body has 70000 vertices.".into(), steps: vec!["Try again.".into()], action: None };
        assert_eq!(translations("", Some(&own_cause))[CHINESE].help, Some(Help { cause: own_cause.cause.clone(), steps: vec![in_chinese("Try again.").unwrap().into()], action: None }));
        assert!(translations("", Some(&Help { cause: own_cause.cause.clone(), steps: vec![], action: None })).is_empty());
    }
    /// A long garment's joint too sharply bent for the cloth is named with its part, and its help says where.
    #[test]
    fn a_too_flat_garment_joint_has_its_own_help() {
        let message = "Cloth validation: Fabric surface axes are too nearly parallel: 飘带A_2_0 (moving part 飘带A_2)";
        let shown = help("validation", message, "").unwrap();
        assert!(shown.cause.starts_with("A long garment part"), "{shown:?}");
        assert_eq!(shown.action.as_ref().unwrap().page, "physics");
        assert!(translations(message, Some(&shown))[CHINESE].help.as_ref().unwrap().cause.contains("活动部件"));
    }
    /// The three refusals of the surfaces from the model's file each have their own help, in Chinese too.
    #[test]
    fn surfaces_from_the_model_s_file_have_their_own_help() {
        let material = "models/heroes_staging/test/materials/prepared/veil.vmat";
        let picture = "models/heroes_staging/test/textures/builder/0123456789abcdef.tga";
        for (message, cause, page) in [
            (format!("Material source missing for its surface from the model's file: {material}"), "The build writes each material's file", "build"),
            (format!("A colour picture cannot be read for its transparency ({material}: {picture}): The image format could not be determined"), "The model's own file draws this material", "appearance"),
            (format!("A transparency mask cannot be written ({picture}): a file named models/heroes_staging/test/textures/builder/0123456789abcdef_tga_dmb_alpha.png is already there"), "From a colour picture's transparency", "build"),
        ] {
            let shown = help("validation", &message, "").unwrap();
            assert!(shown.cause.starts_with(cause), "{message}: {shown:?}");
            assert_eq!(shown.action.as_ref().unwrap().page, page);
            let chinese = translations(&message, Some(&shown))[CHINESE].help.clone().unwrap();
            assert_ne!(chinese.cause, shown.cause, "{message}");
            for (english, translated) in shown.steps.iter().zip(&chinese.steps) {
                assert_ne!(english, translated, "{message}");
            }
        }
    }
    /// The three refusals of a face layer at build each have their own help, in Chinese too; a picture
    /// whose format could not be determined is not sent to the replacement pictures of Extras.
    #[test]
    fn face_layers_have_their_own_help() {
        let material = "models/heroes_staging/test/materials/prepared/blush.vmat";
        let picture = "models/heroes_staging/test/textures/builder/0123456789abcdef.tga";
        for (message, cause, page) in [
            (format!("Material source missing for a face layer: {material}"), "The build writes each material's file, then hides each face layer", "build"),
            (format!("Face layer image cannot be read ({picture}): The image format could not be determined"), "A face layer you show", "appearance"),
            ("Face layer mask cannot be written: An I/O error occurred".to_string(), "For a face layer you show", "build"),
        ] {
            let shown = help("validation", &message, "").unwrap();
            assert!(shown.cause.starts_with(cause), "{message}: {shown:?}");
            assert!(!shown.cause.contains("Extras"), "{message}: {shown:?}");
            assert_eq!(shown.action.as_ref().unwrap().page, page);
            let chinese = translations(&message, Some(&shown))[CHINESE].help.clone().unwrap();
            assert_ne!(chinese.cause, shown.cause, "{message}");
            assert_eq!(chinese.steps.len(), shown.steps.len(), "{message}");
            for (english, translated) in shown.steps.iter().zip(&chinese.steps) {
                assert_ne!(english, translated, "{message}");
            }
        }
    }
    /// A refused project name sends the user to Project name, whether the refusal is the details of
    /// Save or the title of Prepare, Analyze or Build; both read in Chinese.
    #[test]
    fn a_refused_project_name_has_help_and_chinese() {
        use crate::app::{AppError, Application};
        let folder = tempfile::tempdir().unwrap();
        let application = Application::new(folder.path().join("state")).unwrap();
        let mut project = deadlock_project::Project::default();
        project.name = "角色/2".into();
        let saved = application.save_project(&folder.path().join("p.dmb.json"), project).unwrap_err();
        assert!(saved.details.contains(deadlock_project::PROJECT_NAME_RULE), "{saved:?}");
        assert_eq!(saved.help.as_ref().and_then(|h| h.action.as_ref()).map(|a| a.page.as_str()), Some("project"));
        assert!(saved.translations[CHINESE].help.as_ref().unwrap().cause.contains("任何语言的字母和数字"));
        let titled = AppError::from(deadlock_core::CoreError::Integrity(deadlock_project::PROJECT_NAME_RULE.into()));
        assert_eq!(titled.help.as_ref().and_then(|h| h.action.as_ref()).map(|a| a.page.as_str()), Some("project"));
        assert!(titled.translations[CHINESE].message.as_deref().unwrap().starts_with("项目名称必须以字母或数字开头"));
    }
}
