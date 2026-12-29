# How to make a Deadlock character mod

This tutorial takes you from a character model to a mod in Deadlock. You end
up with a VPK in the game's `addons` folder that replaces a hero's model with
yours. Deadlock Mod Builder, an open-source Windows app, leads you through six
steps. Blender runs in the background to prepare the
model; no separate Python installation is needed.

This page is the quick path. The [handbook](handbook/README.md) has a short,
plain page for every page, tab and choice of the app, and the
[model preparation guide](MODEL_PREPARATION.md) explains every step in detail.

## What you need

- Windows 11 x64. Windows 10 x64 should also work.
- [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
  The installer adds it if it is missing.
- These four tools:

  | Tool | Used for |
  | --- | --- |
  | Deadlock, installed through Steam | Choosing heroes, building and installing |
  | [Blender](https://www.blender.org/) 4.2–4.5, 5.0, 5.2 LTS (recommended) or 5.3 | Preparing Blender, FBX, glTF and MMD models |
  | [Source 2 Viewer CLI](https://github.com/ValveResourceFormat/ValveResourceFormat/releases) | Extracting and decompiling game assets |
  | [Reduced CSDK 13](https://deadlockmodding.pages.dev/modding-tools/csdk-13) | Compiling the materials and the hero model |

- A rigged humanoid character model: a Blender, FBX, glTF/GLB, MikuMikuDance
  (.pmx, .pmd) or prepared DMX file. Rigs with Mixamo, Rigify, DAZ, Character
  Creator, MMD or ValveBiped naming work, and so do unusual bone names. Bodies
  that are not humanoid, such as quadrupeds, still need a manual source copy
  (see [Limits](MODEL_PREPARATION.md#limits)).
- For a MikuMikuDance model only: the free
  [MMD Tools](https://extensions.blender.org/add-ons/mmd-tools/) add-on in the
  Blender the app uses. In Blender, open Edit → Preferences → Get Extensions,
  search for MMD Tools and click Install.

The app does not include Valve tools, game files or third-party character
models: you bring your own model. The app runs Blender and the game's resource
tools on files you choose and writes to your Deadlock installation's `addons`
folder, so only open source files and projects you trust.

## Install and set up

1. Download `DeadlockModBuilder-v<version>-windows-x64-setup.exe` from the
   [Releases](https://github.com/OverseerAlbedo/deadlock-mod-builder/releases)
   page. Each release lists the installer's SHA-256.
2. Run the installer and start **Deadlock Mod Builder**.
3. On first start the new-user guide opens. Choose your language on its first
   card (you can change it later in **Settings → General**). Then point the
   app at the four tools
   (**Detect tools** finds most of them), click **Save and check tools**, then
   **Test my setup**.

The switch in the top bar chooses Simple or Expert. Simple is the default and
shows only what a first mod needs. Choices you must make are never hidden.
**Explanations**, in the head of the pages, chooses how much explaining text you
see: **Full**, or **Short**, which folds it behind a **?**.

The pages share one plan: the step and its state in the head, the page's parts,
where it has several, as a row of boxes (its tabs), the 3D view on the left
where the page has one, and the main button in the bar at the foot.

**Settings → Appearance** changes the app's colors: three built-in themes and
twenty new ones, seven of them light. Every 3D view has a **Light backdrop**
button for a lighter background.

## Step 1: Character & model

Pick the hero model to replace and your model file. The hero picker lists the
model the game loads under the hero's name, and marks roster models the game
does not load as *Not used in game*. Choose the main hero model unless you want
an alternate variant.

If your gun is in a separate file, you can also choose an optional **Gun from
another file** here.

A Blender, FBX, glTF or MMD model goes straight to step 2 and is prepared
automatically. When you come back to this page, **Setup progress** shows what is
ready and what still needs you.

![Character & model step](images/character-and-model.png)
*Character & model: pick the hero to replace and your model file. The pictures on this page use a plain example model.*

## Step 2: Prepare model

This step fits your model to the hero's exact skeleton.
**Prepare automatically** inspects your file, applies the suggestions, checks
the result, converts it and uses the model in one go, then continues to step 3.
Your own file is never written.

Preparation usually finishes on its own. If it stops, it names what to decide,
such as a joint match or a shape-key choice, with a button to each spot. When
your model has shape keys, **Shape key handling** is a required choice (the
**Shape keys** tab): keep the saved shape, use the base shape, or choose an
expression with a slider for each shape key.

After the check, the head of the page names your file and holds its menus, such
as **Model file & orientation** (to choose another file or check it again) and
**Scene objects**. The 3D view stays on the left while you go through the tabs,
a row of boxes in two groups. **You set** holds **Gun**, **Shape keys** (when
your model has shape keys), **Moving parts** and **Fit & review**. **Found
automatically** holds **Body roles** and **Joint matches**; Simple mode shows
these two only when something needs a choice, or after **Edit matches**. Each box
shows a short status. Load
*Joint check* to see labels on the character: click a joint's label on
**Body roles** to select it, and the part of your model that its bone moves
lights up. On **Gun**, the gun's fit preview and its adjust buttons take the
place of the 3D view.

On **Fit & review**, the defaults suit most models. With **Preserve source
proportions** (the default), your model keeps its own arms: its shoulders and
arm lengths stay, and its hands follow the hero's hands so guns sit in its
palms (**Arms → Arms fitted to the hero** puts them on the hero's joints
instead). If the knees stretch in
deep bends, try **Leg joints → Hip joints, and legs on the hero's joints (no
resizing)**. If the shoes reach below the floor, **Feet on the floor → Shorten
the shins** shortens only the shins so the soles stand on the floor; it is the
default wherever it is offered. If your character should be smaller or larger
than the app makes it, change **Proportions → Character size** (offered when the
model keeps its own proportions). The handbook's
[Which choice](handbook/choose-feet-on-the-floor.md) pages explain each choice.

When you open a project prepared by an earlier version, Prepare model may show
the card "Your model was prepared with an earlier version of the app." Your
model still builds as it is; **Prepare model again** uses what the app does better
now.

## Step 3: Appearance & weapons

Check the gun fit in the 3D preview, review the materials and textures, and
accept them. The page has four tabs in a row of boxes (**Materials**, **Gun**,
**Face**, **Accessories & props**), and menus in its head: **Model** (replace or
analyze the model, import a source package), **Mesh options**, **Texture
folder** and, in Expert mode, **Saved inputs**.

- The gun: if your model contains a gun, the **Gun** tab offers to fit it
  onto the hero's gun, leave it out, or keep it in the hand. Using your gun
  instead of the hero's is recommended and preselected. The preview shows your
  gun over the hero's own. Drag one of the three colored arrows on the gun to
  move it. If the gun points backwards, use **Flip direction**; other buttons
  turn, tilt and move it in fine steps. **Apply gun changes** prepares the model
  again in one click.
- Materials: textures are found in your model's materials. On the
  **Materials** tab, click a material in the list or a part of the character
  in the 3D view, check its images, then tick **I have reviewed this material
  choice**; **Next to review** goes to the next one, and **Accept all** takes
  every resolved choice at once. Colors are changed in **Extras → Colors**.

![Gun fit preview](images/gun-fit.png)
*Appearance & weapons: the fit preview shows your gun over the hero's own, with arrows to drag it and buttons to turn, tilt and move it.*

## Step 4: Mesh mapping

This step says which of your meshes each part of the hero shows in game. Your
meshes are named after your source (Body, Face), not after the hero's render
nodes, so the page offers a **suggested mapping**: **Apply suggested mapping**
puts every mesh no render node uses on the body in one click, keeps the hero's
weapon parts and the things the hero carries, and switches off the hero's other
parts. Nothing is applied until you click it. The preview on the left shows how
your model turns out with the mapping as it stands. On the right, the hero's
parts stand in lanes: **Needs a choice**, **Your meshes**, **Kept from** the
hero and **Switched off**. Each part has three buttons: **Yours**, **Keep** and
**Off**. **Not shown in game** names any of your meshes that would be missing in
game, with a button that adds them to the main node.

On some heroes the weapon is part of the body mesh; the page lists the hero's
own pieces in the opened part with a **Keep** switch, and weapons are kept.
**Analyze and continue** analyzes the project and goes on to step 5.

## Step 5: Physics & preview

Hair, tails, ears, skirts, cloth and streamers can move on their own. When your
model keeps such parts, Prepare model has already chosen **Automatic secondary
motion** on the **Physics mode** tab (otherwise choose it there); fine-tune their
movement on **Fine-tune** and switch parts on or off on **Moving parts**. The
character preview stays beside every tab; click a label on the character to
fine-tune that part type.

**Movement**, beside **Still** in the preview's bar, plays the hero's own clips on your
character: stand, run (forward, back and to each side), stop, jump and fall.
With Automatic secondary motion it simulates the game's own cloth model, so the
moving parts move much closer to what you see in game; still check them in a
match.

A cloak or cape that hangs from the chest is moved as a long skirt, so its back
swings out when running and settles when standing; it shows under **Long skirts**
on **Fine-tune**.

![Physics & preview step](images/physics-and-preview.png)
*Physics & preview: look at your prepared character in 3D and choose how its moving parts move.*

## Step 6: Build & install

Analyze, build and install. The app inspects the project, compiles the model
and materials, packs the VPK and installs it. The checklist on this page lists
what still needs a choice; its mesh mapping row opens step 4.

If a check blocks the build, fix the reported input. Bypassing a check produces
a broken or unchanged mod. Analyze also reports a VPK slot another mod uses.

![Build & install step](images/build-and-install.png)
*Build & install: the project checklist before building.*

After a build, **Last completed build** shows the mod's size and what takes the
space; a note says when your textures are much larger than the hero's own.

Projects are saved as `.dmb.json` files.

**Installed mods**, a tab of its own on this page, lists every VPK in the game's
`addons` folder. The first row is the app's shared hero tags file: it holds the
tag words of all your mods, so the tags of several mods show together. When it
no longer matches (after a game update, for example), click **Rebuild the tags
file**. See [Installed mods and the hero tags file](handbook/installed-mods.md).

## Check it in the game

Check the character in Deadlock. The Build & install page lists what to look at
in game. A successful build and the previews do not replace a look at the
character in a match. Look at:

- the grip, aim and muzzle position (shots and muzzle flashes come from the
  original muzzle bones);
- elbow and knee bending;
- clipping;
- for heroes with a gun in each hand, the two-gun animations;
- how the moving parts move.

## If something goes wrong

- **A path is red in Settings:** use the **Use …** fix it offers, or **Fix all …
  marked paths**, then **Test my setup**.
  See [Setup](TROUBLESHOOTING.md#setup).
- **Preparation stops:** the Prepare model step names the object or joint and
  offers a button to it. Rigs driven by live controls may need a baked export.
  See [Models and mapping](TROUBLESHOOTING.md#models-and-mapping).
- **The gun points backwards or is upside down:** flip or roll it in the fit
  preview, then check aim and grip in game. See
  [Guns](TROUBLESHOOTING.md#guns).
- **Wrong model in game:** check the hero's model path, the VPK slot and
  conflicting mods. See [Guns](TROUBLESHOOTING.md#guns), which also covers
  choosing the hero's main model.
- **Movement differs in game:** the preview comes close to the game's cloth
  but is not exact; adjust the Fine-tune sliders, analyze and build again. See
  [Physics](TROUBLESHOOTING.md#physics).
- **You need help:** use **Logs** and **Step timings** to find the failing
  stage, then report it with the text from **Copy for support**. See
  [Logs](TROUBLESHOOTING.md#logs).

## Next steps

- [Simple and Expert](MODEL_PREPARATION.md#simple-and-expert): what the
  Expert mode shows.
- [Guns](MODEL_PREPARATION.md#guns): heroes with two guns, a gun from another
  file, and gun charms.
- [Moving parts](MODEL_PREPARATION.md#moving-parts) and
  [the movement preview](MODEL_PREPARATION.md#fine-tune-and-the-movement-preview):
  part types, Fine-tune sliders and saved presets.
- [Colors](MODEL_PREPARATION.md#colors): recolor the hero's own clothes, or
  your replacement model's materials, by clicking a color on the character.
- The other Extras: [sounds](MODEL_PREPARATION.md#hero-sounds),
  [effects](MODEL_PREPARATION.md#hero-effects),
  [item icons](MODEL_PREPARATION.md#item-icons),
  [item names](MODEL_PREPARATION.md#item-names),
  [ability objects](MODEL_PREPARATION.md#ability-objects) and
  [map textures](handbook/map-textures.md).
- [Motion](MOTION.md): play the hero's animations on your character and
  replace a clip, also with your own animation or with a game animation:
  another hero's, or one of the hero's own.
- [Select screen](handbook/select-screen.md): its own page in the sidebar for
  the hero select screen: the menu animations, the roster picture, the name
  picture (an SVG or a PNG), the hero's three tags and the ability pictures.
- [Projects and installed mods](PROJECTS.md): Undo and Redo, a copy of your
  project for another hero, and the list of installed mods.
- [The handbook](handbook/README.md): a short page for every page and choice,
  a glossary and answers to common questions.
- [Troubleshooting](TROUBLESHOOTING.md): compatibility limits and fixes for
  common failures.
