# Questions and answers

Short answers to the questions newcomers ask most. Each links to the page with
more.

## Getting started

### Do I need to know Blender?

No. The app runs Blender in the background. You need Blender installed, but you
do not need to open it. See [What you need](what-you-need.md).

### Which model files can I use?

Blender, FBX, glTF/GLB and MikuMikuDance (.pmx, .pmd) files with a skeleton,
and game-ready DMX files. A model without a skeleton can still be prepared, but
moves less well.

### Simple or Expert?

Start with **Simple**. It shows what a first mod needs, and never hides a
choice you must make. See [The app window](the-app-window.md).

### Do I have to go through every step?

Yes, but most steps finish by themselves. **Prepare automatically** on step 2
usually goes straight to step 3.

### Where did the explanations go?

**Explanations** at the top of the page is on **Short**: point at a **?** to
read one, or choose **Full**. See
[Explanations: Full or Short](the-app-window.md#explanations-full-or-short).

## Fitting

### My character is too big or too small.

With **Preserve source proportions**, set **Character size** on **Fit & review
→ Proportions** and prepare again. See [Fit & review](fit-and-review.md).

### My character's arms or legs look wrong in game. What do I change?

Start on [Which choice: Model fitting](choose-model-fitting.md). For the arms,
see [Own arms](choose-own-arms.md); for knees,
[Leg joints](choose-leg-joints.md); for feet,
[Feet on the floor](choose-feet-on-the-floor.md).

### How big is my mod, and what makes it big?

After a build, **Last completed build** on Build & install shows the size and
what takes the space. See
[The size of your mod](build-and-install.md#the-size-of-your-mod).

### My model is hard to see in the 3D view.

Click **Light backdrop** in the view's bar. See [3D views](the-app-window.md#3d-views).

### The shoes go through the floor.

Choose **Shorten the shins** (or another Feet on the floor way) on **Fit &
review → Feet** and prepare again. See
[Which choice: Feet on the floor](choose-feet-on-the-floor.md).

### The gun points backwards.

On the **Gun** tab, click **Flip direction**. To move the gun, drag its arrows
in the 3D view. See
[Prepare model: Gun](prepare-gun.md).

## Moving parts

### Why does the hair not move?

**Physics mode** is probably **Preserve original physics**: the hero's own
cloth moves only parts on the hero's own cloth joints, none of your model's.
Choose **Automatic secondary motion**. See
[Step 5: Physics & preview](physics-and-preview.md).

### The preview and the game look different.

The preview comes close to the game's cloth, but it is not the game. Change
the [Fine-tune](fine-tune.md) sliders, build, and look in a match.

## Building and installing

### Where does the mod go?

Into the game's `addons` folder, as `pakNN_dir.vpk`. The app puts it there
when you click **Build mod**. See [Step 6: Build & install](build-and-install.md).

### Can I have several mods at once?

Yes, each with its own VPK slot. Two mods that change the same hero's model do
not mix: one wins. **Installed mods** shows which files overlap.

### How do I remove a mod?

Delete or move its file from the `addons` folder. **Installed mods → Details →
Show in folder** shows it.

### Do I need to build again after a game update?

Often, yes. Build and install your mods again after a game update, especially
for the name picture. **Installed mods** says when a mod needs an update. Hero
tags, item changes and map textures are not in your mods: when Installed mods
says their file is out of date, click **Rebuild the tags file**, **Apply item
changes** or **Apply map texture changes** (every install writes them again too).

### The build stops because a game update changed a file I replaced.

Open the marked box on Extras or Select screen, compare the two and click **Keep
my replacement**, or choose another file. See
[When a change needs you](extras.md#when-a-change-needs-you).

### My hero tags disappeared.

Click **Rebuild the tags file**. See
[Installed mods and the hero tags file](installed-mods.md).

## Extras and the select screen

### Can I change sounds or icons without a new model?

Yes. On **Extras → Build options**, untick **Include replacement model and
textures** to build only the extras. See [Extras](extras.md).

### Do my item names show for everyone?

No. Mods are on your PC: you see them, other players do not. Item changes never
go into a mod: the app applies them on this PC, for every hero, in one items
file of its own. See [Extras: Items](items.md).

## Help

### Something failed. What do I send?

Open the error, click **Copy for support**, and paste it into a bug report with
the app's version, the model's file format, the hero and your steps. See
[Logs](../TROUBLESHOOTING.md#logs).

### Is this an official Valve tool?

No. It is an unofficial, free and open-source tool.
