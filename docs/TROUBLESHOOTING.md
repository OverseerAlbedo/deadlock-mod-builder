# Troubleshooting and compatibility

## Icons shown as view-only or too dark

Use **Extras → Reload assets** first. Most of the game's pictures can be
replaced; a picture marked **View only** cannot be replaced yet, and its
**File details** say why. Very old versions of the app also refused ordinary
pictures and showed some too dark; update the app if you still use one.

Drop a PNG or JPG onto the selected icon and analyze/build again. Existing
prepared models can be reused. The expanded path handles ordinary 2D color
icons across heroes without a texture compiler; it preserves visible dimensions,
GPU padding and mip count, with lossless RGBA storage for GPU textures. This can
increase texture size. Embedded PNG textures keep PNG storage.

An atlas, cubemap, array, volume, virtual texture, unknown format or malformed
file still requires different handling. **File details** explains a remaining
restriction. Sound and particle replacements continue to use their existing
format and compatibility checks; this does not make arbitrary files interchangeable.

## Setup

Save Settings before checking them. Select `blender.exe`, the original game archive and the Community SDK with its compiler. Reduced CSDK 13 (`game/bin/win64/resourcecompiler.exe`) compiles materials and hero models, so nothing else is needed; with the model compiler backend on auto it compiles the models even when a model toolset is set. The older setup, Reduced CSDK 12 (`game/bin_cs2/win64`) with a model toolset downloaded from Steam, keeps working (Settings → Advanced → Downloaded model toolset (older setups)); the sidebar's Notifications show the steps to move to Reduced CSDK 13. Do not mix unrelated compiler DLLs.

The Blender bridge accepts 4.2–4.5, 5.0, 5.2 LTS and 5.3; 5.2 LTS is recommended. Newer source files may still depend on features or add-ons absent from the installed version. An import error should be diagnosed from the final Python exception, not only Blender's configured exit code 23.

The app works with Source 2 Viewer CLI 21.1 and 21.2. Changing the Source 2 Viewer CLI makes the app extract the hero's game files again at the next Analyze or build. A Source 2 Viewer release newer than the app knows can extract a hero model in a source format the app does not read yet; the build then stops at *Prepare model compiler and ModelDoc* with "Unsupported ModelDoc… source format". Update the app, or choose the previous Source 2 Viewer CLI in Settings and build again.

## Models and mapping

Automatic roles and weighted-bone suggestions need review on unfamiliar rigs. Rigs with generic or unusual bone names are recognized from their skeleton structure; sources exported lying down are rotated upright. Extra characters, cameras, lights, hidden objects, scenery, missing materials and partly weighted vertices are handled automatically - open the **Scene objects** menu in the head of **Prepare model** to see what was kept or set aside and to override it, then click **Inspect again with these choices**. Unsupported live controls that change the rest shape may still need a baked/exported character. A successfully prepared preview does not prove native compilation or in-game compatibility. See [model preparation](MODEL_PREPARATION.md) for the full list.

When **Build & install** says that the model has to be prepared again, a choice or a file changed after the model was prepared: click **Prepare model** again, then build.

Separate body and face/part rigs can be imported when there is one clear character and the part has a verified attachment. The importer preserves offset rest bones instead of forcing differently placed bones together, and reports any clearly detached props excluded from character preparation. Rig names and bone counts do not decide which object is the character. Import and inspect the original file again after updating from an earlier rejected import.

If attachment, relative scale, live controls or independent part physics still prevent merging, use a source copy with one shared character armature. Do not delete face/outfit meshes or apply arbitrary joins just to bypass the error. Keep external texture folders next to an unpacked `.blend`; the importer cannot recover image files absent from the download.

### Guns

If the source contains a gun, the **Gun** tab (on **Prepare model** and on **Appearance & weapons**) offers to fit it onto the hero's gun, leave it out, or keep it in the hand. *Replace* is only available when the hero's gun is part of the hero model. When the hero's gun is a separate model, the app makes that model from your gun and builds it into the same mod; on **Appearance & weapons → Gun**, **Heroes whose gun is its own model** can also create a weapon project from the same file. A hero whose gun is part of its body mesh has no separate gun to replace: the Gun tab says so, and the build keeps that gun beside your model (switch it off on Mesh mapping). Look at the **Gun fit** view; if the gun points backwards or is upside down, use **Flip direction** or the **Roll** buttons. Shots and muzzle flashes come from the original muzzle bones, so check aim and grip in game.

Choose the main hero model unless an alternate variant is intended. A valid VPK targeting an unused model path can compile without visibly replacing the character being tested. The character picker reads the installed game's hero definitions: the model the game loads is listed under the hero's name, and roster models it does not load are marked *Not used in game* (for example Rem loads `familiar_wip.vmdl`, not `familiar.vmdl`). Analyze warns when a saved project still targets such a model; choose the game's model, then prepare and build again. Check the installation slot and disable conflicting mods when diagnosing this.

## Physics

Automatic mode operates on preserved secondary groups and available mesh evidence. Narrow straps, long streamers, broad skirt panels and upper attachments have different treatment. An explicit override can intentionally prevent automatic classification. Re-analyze a changed project and rebuild to apply a new plan.

Halos, hats, crowns, hairpins and other rigid accessories stay on the head instead of receiving hair motion. Breast motion is switched on and off on the **Physics & preview** page (**Fine-tune** → **Breast motion**), together with its amount (**More movement** for a bigger bounce, **Stiffer** for less). When the prepared model has breast bones, that applies at the next Analyze and Build without preparing the model again. When it has none, the switch says so: on **Prepare model → Moving parts**, **Keep or add breast bones (for breast motion)** must be on; click **Inspect again to add breast bones** (they are added where the chest has breasts, or the reason is shown), then click **Prepare model**.

The app cannot test every combination of source character, target hero, motion and game version. A successful build and the previews do not replace a look at the character in a match.

## Disk space

Projects are built in the workspace folder (by default `%LOCALAPPDATA%\DeadlockModBuilder\workspaces`), and each project also has working copies in the Community SDK folder (material folders, and `dmb_<id>_model` model folders, since Reduced CSDK 13 compiles the model). An older setup that still compiles models with a downloaded model toolset also has model folders in the toolset folder. Storage lists the folders in the Community SDK chosen now; after moving from Reduced CSDK 12 to 13, the working folders left in the old SDK folder go away when you delete that folder. **Settings → Storage** shows how much each project uses and clears data the builder can recreate: old model preparations, older backups, build caches, compiler working folders and leftovers of interrupted operations. Data a saved or open project still uses, built VPKs and workspaces with a build lock are kept. **Remove…** deletes all stored data of one project (its saved project file stays; installed mods are not touched). Retention choices are saved with the other settings.

## Logs

Use **Logs** to save complete application/tool output and **Step timings** to see the failing stage. Include the app version, selected hero/model path, source format, exact error, reproduction steps, and relevant logs with a bug report. Remove private paths/account information before posting publicly. Do not upload a complete game dump to a bug report.

## Portable build

Extract all files before launching. Keep `native/cloth-reader`, `physics-references`, and `licenses` beside the EXE. Install WebView2 Runtime if absent. The ZIP version still saves settings and workspaces in the Windows user profile.

For a CI failure, download `DeadlockModBuilder-Windows-validation` from that run and inspect the first failed command. The workflow tests/builds only; it has no release-publishing permission.

## The camera is sideways or too low with a model mod (game update of October 16, 2026)

The October 16, 2026 game update changed how attachments parented to the `root_motion` bone are stored in compiled models: the bone's rotation is no longer baked into them. The game's own hero models were recompiled; a mod compiled before that date still carries the old values, so its camera pivots (`standing_pivot`, `crouching_pivot`) and a few other root attachments are rotated by 90 degrees in a match. Every hero-model VPK built before the update is affected, whichever tool made it; VPKs that only replace materials, sounds or icons are not.

Two ways to fix it:

- **Build & install → Installed mods → Check installed mods** lists every VPK in the game's addons folder with its state. **Update** rewrites the affected hero models in place (the attachments take the game's current values; custom attachments on the root bone are converted by the same rule) and keeps the previous file as a backup. This works for any single-file VPK, including mods made elsewhere.
- **Rebuild** the project: a build always decompiles the current game model and, since this version, takes the attachments from the game's compiled model regardless of the decompiler.

## The model has no skeleton

**Prepare model** says "This file has no skeleton" when the meshes carry bone weights but the skeleton (the armature) was not saved with them. The app can still prepare the model: it leaves those weights out and makes new ones from joint positions it estimates from the body's shape. Click **Continue with automatic weights** to do that. The result moves less well than a model with its own skeleton, and some choices (such as **Shorten the shins** and own arms) need a skeleton. The better fix is **Choose another model file**: a file that includes the skeleton, for example an FBX or the original model the mesh came from, or the same model with the skeleton added back in Blender.

## Knees stretch or the feet sit in the floor

These come from **Prepare model → Fit & review**. Each change needs **Prepare model** again.

- Knees that stretch in deep bends (jumping, crouching): under **Legs** (**Leg joints**), try **Hip joints, and legs on the hero's joints (no resizing)**. **Check for problems** suggests it by itself when your model's pelvis bone sits away from its hip joints, or when the hero's legs are much shorter than your model's while it keeps its own arms. Leg joints is offered only with **Preserve source proportions**.
- Shoes that reach below the floor, or feet that float: under **Feet** (**Feet on the floor**), choose **Shorten the shins** when Leg joints puts the legs on the hero's joints, or **Shorten or lengthen the legs** or **Move the whole character up or down** otherwise. **Last conversion**, in the bar at the foot of the page, says what the last preparation measured.
- A message that a Feet on the floor way "cannot be used with this Leg joints choice": the two choices take the legs to different places. Choose another Feet on the floor way; the page says which ones go together.

## Moving parts do not move

- **Physics & preview → Physics mode** must be **Automatic secondary motion**: **Preserve original physics** keeps the hero's own hair and cloth movement, which moves only parts on the hero's own cloth joints, and leaves your model's own hair and clothes still. With kept moving parts the page says how many stay still.
- Your model's hair, cloth and tail bones must be kept: **Prepare model → Moving parts → Keep existing physics bones (rig only)** on, then **Prepare model** again.
- A part set to **Rigid — follows its bone** on the **Moving parts** tab is not simulated.
- After a change, **Analyze project** again (the page offers **Analyze now**), then build.

A cloak or cape that hangs from the chest is moved as a long skirt and shows under **Long skirts** on **Fine-tune**.

## The VPK slot is taken

The game loads only files named `pakNN_dir.vpk` with a two-digit number; `pak01` is the game's own, so mods use 02 to 99. **Build & install** says when the number of your project is used by another mod in the game's `addons` folder. Click **Choose free slot** (under **Customize build → Output settings**) to take the first free number, or tick **Replace an existing installed VPK at the selected slot** if you really want to replace that file. Your own earlier build of the same project is replaced without asking. The app's own files in the `addons` folder (the shared hero tags file, the items file and the map textures file) each take a number as well; a mod never takes theirs.

## Hero tags do not show

The tag words of all your mods from this app are in one shared hero tags file in the `addons` folder. The app checks it when it starts and when **Installed mods** opens, and says so in a notice and a notification when it no longer matches:

- **out of date**: the game was updated, or a mod with tag words was removed or switched off, or an install stopped before the file was written;
- **missing or was changed**: the file was deleted or something else changed it;
- **switched off**: a mod manager switched it off; the app leaves it alone until you switch it on again.

Click **Rebuild the tags file** (also on the file's row in **Build & install → Installed mods**, and in one line under **Select screen → Hero tags**). The app never rewrites the file by itself. For the same hero, the mod installed last wins. A mod from elsewhere that changes the hero text does not show its text while this file is installed; Installed mods says so on its row. After a game update, the notice says the file is out of date: click **Rebuild the tags file**.

## Extras or Select screen changes are missing in game

- A change is built only while its **Include in build** switch is on; **Paused** means it is off.
- **Pause all extras**, in the bar at the foot of **Extras**, pauses every extra at once, and **Enable project customization** (under **Build options** beside it) must be on. A banner "Your saved extras are paused" says so, with **Enable customization**.
- A shared game file (marked **Shared**, or a material marked **Also used**) is changed only when you tick that it may change other heroes or models too.
- Build and install the mod again after every change, and after a game update. Hero tags, item changes and map textures are not in the mod: an install applies them, and after a game update **Rebuild the tags file** (on **Installed mods**), **Apply item changes** and **Apply map texture changes** write them again.
- **File not found** marks a file of yours that was moved, renamed or deleted since you chose it; the build stops at it. Put the file back at its place, or choose it again where the mark stands. **Character & model**, **Prepare model**, **Appearance & weapons**, **Physics & preview** and **Motion** mark such files the same way.
- **Changed by a game update** means that the game changed the file you replaced; Analyze and the build stop at it (for an item icon, **Apply item changes** does). Look at your replacement, then click **Keep my replacement** (**Keep my color** for a color) to keep it as it is, or remove it. **Reload assets** looks for such files.

## The name picture is drawn as it is

When **Select screen → Name picture** says "The app cannot measure this picture", the SVG has text, styles, transforms, effects, reused shapes or a drawing program's own data in it. Only **As drawn** works then. In your drawing program, turn text into shapes (paths), apply the transforms and save as plain SVG, then choose the file again. An SVG with an embedded or linked picture is refused: the game draws only vector shapes in the name picture. A PNG is traced into vector shapes when you choose it.

## A clip does not fit

On **Motion** and **Select screen → Menu animations**, a clip file must be made for the hero's skeleton, with the same length, events and travel (root motion) as the game's clip: only the poses may differ. The build stops on a clip marked **Does not fit**. **Make it from my animation** and **A game animation** keep the game's length, events and travel, so they always fit. When a clip cannot be made or taken, the message names the one reason that applies.

## The 3D view stays empty

Nothing loads by itself unless **Settings → General → Load 3D previews automatically** is on: click the view's button (**Load preview**, **Show my character**, **Show this object** and the like). The views need a graphics driver that supports WebGL 2. A model from Blender, FBX or MMD starts Blender for its preview, which takes a while on a slower PC.
