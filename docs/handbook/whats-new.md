# What is new in this version

The biggest changes of versions 0.15.0, 0.15.1 and 0.16.0 since version
0.14.6, in plain words. The [changelog](../../CHANGELOG.md) lists every change.

## New in version 0.16.0

- **A menu animation that keeps playing while the hero is hovered**:
  **Loop** on the hover animation of the hero selection screen, also on a pose
  the game stores as a single frame. See
  [Menu animations](menu-animations.md#how-it-plays).
- **The hero's cloth keeps moving** under a replaced menu animation, in a
  project that keeps the hero's own model; a switch on the animation's card
  turns it off.
- **Game view** shows an animation of the hero selection screen from that
  screen's own camera. See [Menu animations](menu-animations.md).
- **Automatic secondary motion** moves coats, sleeves, capes and skirts more
  like the game's own heroes' cloth, and Prepare model finds more moving
  parts; a project keeps up to 1,024 moving-part groups. Build the mod again
  before installing it. See [Physics & preview](physics-and-preview.md).
- **Breast motion** is off for new models unless **Settings → General →
  Breast motion for new models** is on, and off keeps every breast bone still.
  See [Fine-tune](fine-tune.md).
- **Smoother hips** on Fit & review → Legs, recommended and ticked for a new
  model; a project made with an earlier version keeps it unticked. See
  [Which choice: Leg joints](choose-leg-joints.md#smoother-hips).
- **Materials** drawn from both sides, and transparency from the color
  picture on MMD, glTF and Blender files; a model from an FBX file no longer
  comes out fully metal. A gun chosen from another file follows the same
  rules. **Prepare model again** to get these.
- **Extras → Colors** works by pointing and clicking, and colors on Effects
  and Hero tags are chosen in the same color square. See [Colors](colors.md).
- **The animation card** on Motion and Select screen has tabs for its three
  ways and one **How it plays** list. See [Motion](motion.md).
- **A project name** may be written in any language, and **Save as…** to
  another file saves a copy of its own. See [Projects](projects.md).

## New in version 0.15.1

- **Hair, tails and other moving parts stay on the hero** when a menu
  animation moves the body on the hero selection screen. Build the mod again
  to get it.
- **Mesh mapping** can switch off a separate part of your own model (an
  ornament on the back, a cape, a hat) and a single piece of a hero's gun kept
  whole. See [Mesh mapping](mesh-mapping.md).
- **The name area** of the hero's name can be made larger or moved, and
  **Size** goes past 100 %. See [Name picture](name-picture.md).
- **Deadman Danny's jetpack effects** are hidden by default with a
  replacement model; **Jetpack effects** on Extras → Effects has a switch for
  each. See [Effects](effects.md).
- **Step timings** opens on a summary, with **Full list** for the table as
  before. See [The app window](the-app-window.md).
- **A hair strand that splits into two long branches** swings like the hair
  around it.

## Looks

- **Twenty new themes.** Thirteen dark ones (such as **Indigo hour** and
  **Kyoto dusk**) and seven light ones (such as **Moss light** and **Snow
  country**). The theme chooser groups and filters them. Each new theme draws
  a faint pattern and its gradient behind the pages; **Settings → Appearance**
  turns them down or off. See [Settings](settings.md).
- **3D views follow the theme**: dark in a dark theme, light in a light one.
  The **Light backdrop** button in each 3D view switches them all.
- **Settings shows one section at a time**: General, Appearance, Folders and
  tools, Storage, Advanced, Shortcuts and about. **Language** is under
  **General**.

## Fitting your model

- **Your model's own arms** is now the default for new models: your model
  keeps its shoulders and arm lengths, and its hands follow the hero's. It is
  a choice inside **Preserve source proportions**. See
  [Which choice: Own arms](choose-own-arms.md).
- **Shorten the shins**: a new **Feet on the floor** way. Only the shins get
  shorter, so taller shoes stand on the floor while the hips and knees stay on
  the hero's joints. See
  [Which choice: Feet on the floor](choose-feet-on-the-floor.md).
- **Shape keys** has its own tab on Prepare model. **Choose an expression
  (static)** gives one slider per shape key, for a smile or closed eyes, with
  readable names, groups and search, and your model in the 3D view follows the
  sliders at once. See [Prepare model: Shape keys](prepare-shape-keys.md).
- **Face in the game (Beta)** on Fit & review: your model's mouth and eyes can
  follow the hero's, where the hero's animations move them; the mouth opens
  where your model's lips follow its jaw bone, and on Abrams it can be made from
  your model's open-mouth shape key where they do not. See
  [Fit & review](fit-and-review.md#face-in-the-game-beta).
- A model prepared by an earlier version gets a card on Prepare model when the
  app now prepares such a model better. See
  [Prepared with an earlier version](prepare-model.md#prepared-with-an-earlier-version).

## The Select screen page

- One page for everything the hero select screen shows, in the order of its
  numbers: menu animations, roster picture, name picture, hero tags and
  ability pictures. See [Select screen](select-screen.md).
- **Name picture**: a PNG works as well as an SVG, and four ways to place it
  (**Fit**, **Fill**, **Stretch**, **As drawn**), with a size and a place.
- **Hero tags of several mods show together**, through one shared hero tags
  file. **Installed mods** lists it with a **Rebuild** button. See
  [Installed mods and the hero tags file](installed-mods.md).
- **Colors of the hero tags and ability icons**: the tag boxes, the tag words
  and the ability circles take colors of your own. See
  [Hero tags](hero-tags.md#change-the-colors).
- **How a menu animation plays**: once, held at one moment or in a loop, at
  its own length, where the game shows it; a taken pose can turn towards the
  camera, and your own pose stands at the hero's height. See
  [Menu animations](menu-animations.md#how-it-plays).
- **Ability pictures** moved here from Extras → Icons.
- **A game animation** (was "Another hero's animation") can also take one of
  the hero's own animations.
- Far more menu animations and match animations can be replaced.

## Moving parts

- **A tick per bone**: leave one bone of a moving part out, and the rest keeps
  moving. See [Leave out one bone](physics-moving-parts.md#leave-out-one-bone).
- Long tails and ponytails swing from just below their root.
- Short pieces all round one arm or leg keep to their own space.
- A cloak or cape that hangs from the chest swings freely at its back, and
  shows under **Long skirts** on Fine-tune.
- These moving-part changes reach a project from 0.14.6 at its next build,
  without preparing the model again.

## Mesh mapping

- The hero's own pieces kept beside your meshes (a weapon, something held in a
  hand) are drawn in the preview, and a piece held in a hand is kept by
  default.

## Build & install

- **The size of your mod**, and what takes the space, after each build and on
  every row of Installed mods. A note says when your textures are much larger
  than the hero's. See
  [The size of your mod](build-and-install.md#the-size-of-your-mod).
- **Marks** show where a change reaches beyond the hero: **All your mods**,
  **Every hero**, **Also used** and **Every match**. **Beyond this hero** lists
  them for the next build. See
  [Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero).
- After updating from 0.14.6, one notice says what happens to the hero tags
  of your older mods. See
  [After updating from version 0.14.6](installed-mods.md#after-updating-from-version-0146).

## Extras and the gun

- **Doorman's little door at a reload** is left out with its glowing outline
  by default; **Extras → Objects → Reload door** can show the game's door or
  put an object of your own in its place. See
  [Objects](objects.md#doormans-reload-door).
- **Extras → Effects** no longer offers to hide the effects of a hero piece
  you keep.
- The **Gun** tab says plainly why your gun cannot replace the hero's, for
  example when the hero's weapon is part of its body.
- **Item icons and item names are no longer put into a mod file.** The app
  applies the item changes of all your projects on this PC in one items file
  of its own (**Apply item changes** on Extras → Items, and every install).
  **Installed mods** lists every change with its project, with **Back to the
  game's own**, **Reset all to default…** and **Make an item pack…** to give
  them away. Mods built earlier keep working. See [Extras: Items](items.md).
- **New: Extras → Map textures.** Replace the pictures in the hideout and the
  posters, ads and banners of the match map, each labelled by where it hangs.
  A change shows in every match and in the hideout for whoever plays on this
  PC. The app applies them in one map textures file of its own (**Apply map
  texture changes**, and every install), listed on **Installed mods** with
  **Use the game's own**, **Reset all to default…** and **Make a map texture
  pack…**. See [Extras: Map textures](map-textures.md).

## Messages

- The red error line says which step stopped, such as "Build failed: …".
- Messages name the pages and buttons the app has today, and say what to do.
- In the Chinese interface, the help of every error is in Chinese too, and
  ability names and hero tags show as the game writes them in Chinese.

## Fixes

- The app no longer keeps Steam from updating the game while it is open.
- A name picture is no longer cut off or drawn too low.
- A mod whose materials share large pictures no longer fails at 2 GiB: each
  picture goes into the mod once.
- A fitted gun no longer comes out upside down on heroes who hold their gun
  at the back of its barrel or by a handle on top.
- Several heroes prepare and build where they stopped before.

> **If it goes wrong**
>
> - See [Troubleshooting](../TROUBLESHOOTING.md).
