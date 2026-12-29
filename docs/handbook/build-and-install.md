# Step 6: Build & install

In this step the app checks your project, makes the mod (a VPK file) and puts
it in the game's `addons` folder.

![Build & install with the Project checklist all Ready](../images/handbook-build-and-install.png)
*Build & install: every row of the checklist Ready, and Build mod waiting in the bar at the foot.*

The parts of the page are boxes near its top. **This build** has **Project
checklist** and **Customize build**; after an analysis, **Found
automatically** has **Analysis details**; **Game and tools** has **Installed
mods** and, in Expert mode, **Developer / compiler tools**. Click a box to
open its part. **Build mod** is always in the bar at the bottom.

## Build your mod

1. Look at the **Project checklist**. Each row (**Character**, **Replacement
   model**, **Compatibility**, **Materials**, **Model mapping**, **Mesh
   processing**, **Physics**, **Motion**, **Output**) says **Ready** or **Needs
   attention**, with a button to the right page. When you open the page, the
   **Replacement model** row can say **Checking…** first; **Build mod** waits
   for that answer. When something changed since the model was prepared, the
   row says what, and its button leads to the page that fixes it.
2. Click **Analyze project**. The app reads the project and the hero's game
   files. This takes a little while the first time.
3. Fix what the list of open items names. Each item has a button, such as
   **Configure mappings** or **Choose free slot**. The detail-level item also
   has its own tick, **I have reviewed the detail levels**: the same tick as
   on **Mesh mapping** → **Detail levels**, so you can tick it here. The item
   about meshes without skin weights has one too, **I have reviewed the meshes
   without skin weights**: the same choice as **Allow unskinned geometry** under
   **Appearance & weapons** → **Mesh options**.
4. When it says **Ready to build**, click **Build mod** in the bar at the
   bottom. While the build runs, the bar reads **Building the mod…**.
5. The app compiles the model and materials, packs the VPK, checks it and
   installs it. **Ctrl+B** does the same from any page when nothing blocks it.

When it is done, a notification says "The mod was built and installed in the
game as …". If hero tags, item changes or map texture changes could not be
applied after the install, a warning says which, why and where to apply them.

## The VPK slot

The game loads only files named `pakNN_dir.vpk`, with a two-digit number from
02 to 99. Your project's number is under **Customize build → Output settings →
VPK slot**.

- **Choose free slot** takes the first free number.
- The tag next to it says whether the number is **Free**, your own earlier
  build, or "In use by another VPK in the game's addons folder".

## Build or only build

Under **Output settings** three ticks decide what happens:

- **Compile replacement model**
- **Package a VPK after validation**
- **Install after successful validation and packaging**

Untick the last one to build without installing. **Validate and install this
VPK** installs it later. When the slot holds your own installed build of this
project, installing replaces it, as **Build mod** does, also after you built
again without installing; another mod's VPK in
the slot is replaced only with **Replace an existing installed VPK at the
selected slot** ticked.

## What changed since the last build

**Since the last build**, beside the checklist or under it in a narrower
window, says when that build was and lists what you changed since, such as
Materials or Hero tags. In the same place, **Output** names the file the build
makes, and **Extras included** counts the extras that go into the mod.

## Check it in the game

After a build, **Last completed build** lists what to look at in a match:

- the character on the hero select screen and in a match;
- arms and elbows while running, aiming and using abilities;
- the gun in the hand, and the fingers around it;
- hair, cloth, tails and other moving parts;
- clipping through the body.

After a build, **Check in game** at the top of the page jumps to this list, and
**Open output folder** opens the folder with the built files.

A good build and the previews do not replace a look in a match.

## The size of your mod

After a build, the card **Last completed build** has a **Size** row:

- the total size and how many textures the mod has;
- a bar split into **Textures**, **Model**, **Sounds**, **Animations** and
  **Other**, with the size of each below it.

Textures usually take the most space. When your textures are much larger than
the hero's own textures in the game, a note says by how much, and how to make
the mod smaller: save those images with their longer side at the size it
names, in your model's folder, then prepare the model again and build. **Show
the large textures** lists the **Largest files** with their pixels and size.

**Installed mods** shows the same size on each row and in its details.

Materials that use the same picture share one texture in the mod, so a picture
used by many materials takes its space once. One mod file holds at most 2 GiB.
A larger mod stops as early as the app can tell: before anything is compiled
when the pictures alone are far too large, otherwise before the mod is packed.
The message names the largest pictures (or files) and the materials that use
them. Save smaller copies of those pictures, choose them for those materials
on **Appearance & weapons → Materials**, then build again.

![Last completed build with the Size row and the large-textures note open](../images/handbook-mod-size.png)
*Last completed build: the size with its bar and legend, and the note on a texture larger than the hero's own.*

## Changes that reach beyond the hero

Most of what you change shows on your hero only. A change that reaches further
carries one of four marks. Hold the pointer on a mark to read what it means.

- **All your mods**: kept in one file for all your mods from this app, which
  merges them. A mod file you give to someone else does not carry it. The hero
  tags and their colors work this way (see
  [Select screen: Hero tags](hero-tags.md)).
- **Every hero**: the game uses one file for every hero, so the change shows on
  every hero while your mod is installed. Item icons and item names are the
  same for every hero too; they are never in your mod file: the app applies
  them on this PC in its items file (see [Extras: Items](items.md)).
- **Every match**: the map is the same in every match and in the hideout, so a
  changed map picture shows there on any hero, for whoever plays on this PC.
  Map textures are never in your mod file either: the app applies them on this
  PC in its map textures file (see [Extras: Map textures](map-textures.md)).
- **Also used**: the game uses this file for other heroes too, so they show
  your change. It is shown only where the game's own data names those heroes,
  as on [Extras: Effects](effects.md) and [Extras: Objects](objects.md), for
  clips on [Motion](motion.md), and for materials on
  [Extras: Colors](colors.md), where the other users are game models. On
  Effects, where the other users are this hero's other effects, an item or other
  game data rather than heroes, its sentence says the game uses the effect in
  other places too.

When two installed mods change the same game file, only one of them shows.

When your next build holds such changes, **Beyond this hero** lists them on
this page, one line per mark, for example "3 hero tags · 1 name area". In
**Expert** mode it also names the game files. Objects and effects other heroes
use are not in this list; their pages mark them.

## Installed mods

The box **Installed mods**, under **Game and tools**, lists every VPK in the
game's `addons` folder. See
[Installed mods and the hero tags file](installed-mods.md).

> **If it goes wrong**
>
> - The slot is taken: see [The VPK slot is taken](../TROUBLESHOOTING.md#the-vpk-slot-is-taken).
> - The mod does not show on the hero: see [Guns](../TROUBLESHOOTING.md#guns),
>   which also covers choosing the hero's main model.
> - The camera is sideways with an older mod: see
>   [the camera fix](../TROUBLESHOOTING.md#the-camera-is-sideways-or-too-low-with-a-model-mod-game-update-of-october-16-2026).
> - The build stops: the error's **What to do** says how to fix it. See also
>   [Logs](../TROUBLESHOOTING.md#logs).
