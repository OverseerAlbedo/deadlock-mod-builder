# Settings

**Settings** is in the sidebar under **Tools**. It shows one section at a time;
pick the section in the row of six boxes at the top.

Each box says how its choices are saved:

- **General** and **Appearance**: **Saved at once**.
- **Folders and tools**, **Storage** and **Advanced**: **Needs Save settings**.
  The button **Save settings** is in the bar at the bottom.

![Settings, Appearance, with the theme chooser](../images/handbook-settings-themes.png)
*Settings, Appearance: the default theme Original chosen, the filter on All.*

## General

- **Language**: **English** or **简体中文**. At the first start the app follows
  your Windows display language. The help under an error is shown in the
  chosen language. The first line of some error messages, the build
  log, Technical details, Copy for support, game names in the Sounds group
  headings and in a few notes (where else an effect is used, for example),
  names the app makes itself (clip, sound and object names) and a few notes from checks and
  steps stay in English. File, bone and material names are never translated.
- **App volume**: how loud the app itself plays sounds, such as one you listen
  to in [Extras → Sounds](sounds.md). **Play a voice line** plays one of the
  game's voice lines to judge it by. Your mod's sounds and the game keep their
  own loudness.
- **Open new-user setup**: opens the setup guide again.
- **Show New-user setup in the sidebar (Getting started)**: hide it once you
  know the six steps.
- **Default fit for new models**: **Preserve source proportions** or **Match
  hero proportions**. See [Which choice: Model fitting](choose-model-fitting.md).
- **Arms for new models**: **Your model's own arms** or **Arms fitted to the
  hero**, for Preserve source proportions. See
  [Which choice: Own arms](choose-own-arms.md).
- **Breast motion for new models**: **Off (default)** or **On**. On: a new
  model starts with Breast motion on when Prepare model finds a chest pair.
  Projects that have the choice keep their own.
- **Load 3D previews automatically**: Prepare model, Appearance & weapons and
  Physics & preview load their 3D view by themselves, once per model. A
  Blender, FBX or MMD model starts Blender for it, which is slow on a weaker PC.
  Off: each view loads with its button.
- **Show ignored notifications again**: only when you ignored one.
- **Show these notices again**: only when you accepted a notice, such as the
  one on [Hero tags](hero-tags.md); it shows the notices once more.

## Appearance: themes

A theme sets the app's colors. The choice works at once and is kept.

- **Built in**: **Original** (as the app was released), **Violet D**, **Mint D**.
- Thirteen dark themes: **Indigo hour**, **Cedar smoke**, **Moon haze**,
  **Kyoto dusk**, **Harbor dawn**, **Sage horizon**, **Kelp forest**,
  **Lantern dusk**, **Tottori dunes**, **Autumn ridge**, **Plum ember**,
  **Shrine gate**, **Red horizon**.
- Seven light themes: **Moss light**, **Yuzu grove**, **Aurora field**, **Low
  tide**, **Fuji morning**, **Snow country**, **Persimmon haze**. They turn
  every page light.

To pick one:

1. Open **Settings → Appearance**.
2. Use the boxes **All**, **Dark**, **Light** and **Yours**, or **Search
   themes**.
3. Click a theme card.

**+ Customize…** makes your own theme from any theme: change each color
(surfaces, borders, text, buttons, the accent) and watch the preview. Your
themes are under **Yours**, with **Edit** and **Delete**.

## Appearance: explanations

**Explanations** is the same choice as the box at the top of the pages:
**Full** shows the explaining text, **Short** folds it behind a **?**. See
[Explanations: Full or Short](the-app-window.md#explanations-full-or-short).

## Appearance: effect and gradient

The twenty new themes draw a faint pattern (lines, dots or grain) and their
color gradient behind the pages. The built-in themes and your own themes have
none. Under the theme cards:

- **Effect**: the theme's pattern. The boxes beside it set how strong it is:
  **Quiet** (the start), **Medium** or **Clear**.
- **Let the effect move slowly**: a slow drift. It stops while a build runs
  and while the window is hidden. When Windows asks for less motion
  (**Animation effects** off in Windows), the effect stands still.
- **Gradient behind the page**: the theme's gradient.

All three start on. 3D views never show the effect or the gradient.

## Appearance: 3D view backdrop

**3D view backdrop** sets the background of every 3D view in the app:

- **Follow the theme** (the start): dark in a dark theme, light in a light
  one.
- **Always dark** or **Always light**.

Each 3D view also has a **Light backdrop** button in its bar. It switches every
view at once, so you can see a dark model better, and its choice is kept here
too.

## Folders and tools

Where Deadlock and the tools are. See
[Settings: Folders and tools](folders-and-tools.md).

## Storage

The app keeps working files for each project. **Storage** shows how much, and
clears what the app can make again.

1. Click **Measure storage**.
2. Look at **Total** and **Can be cleared**, and each project's size.
3. **Clean up all projects…** removes what every project can make again. Built
   VPKs, the data each project uses and the newest backups stay.
4. **Details** on a project shows each kind of data with its own **Clear**
   button. **Remove…** removes all stored data of one project; its saved project
   file stays, and installed mods are not touched.
5. To remove several projects at once, tick them (the box at the top of the
   list ticks every project that can be removed) and click **Remove
   selected…**. One question lists them with their size together; each is
   removed as **Remove…** removes one. The project that is open and one with a
   build lock cannot be ticked. A project whose files another saved project
   uses is not removed either; the message names the reason. If you cancel,
   what was removed before stays removed, and a line in **Storage** says how
   many projects went.

Choices kept with Save settings:

- **Backups kept per file**: how many earlier copies to keep.
- **Keep the previous model preparation**.
- **Clear build caches and compiler folders after each successful build**.

## Advanced

Rarely needed: the Steam folder, an external VPK tool, the animation graph
adapter, and paths for older setups that compile with a model toolset
downloaded from Steam (**Downloaded model toolset (older setups)**). In Expert
mode it also has the compiler choices; leave them on **auto**.

## Shortcuts and about

**Keyboard shortcuts** lists:

| Keys | What they do |
| --- | --- |
| Ctrl+S | Save the project |
| Ctrl+Shift+S | Save the project as… |
| Ctrl+O | Open a project |
| Ctrl+N | New project |
| Ctrl+B | Open Build & install and build when nothing blocks it |
| Ctrl+1 to Ctrl+6 | Go to step 1 to 6 |

Ctrl+Z undoes and Ctrl+Y (or Ctrl+Shift+Z) redoes a change in the project.

**About this build** shows the version, the license and where the source code
is. The link **About this build** at the bottom of the sidebar opens it.

> **If it goes wrong**
>
> - The disk fills up: see [Disk space](../TROUBLESHOOTING.md#disk-space).
> - A path is red: see [Setup](../TROUBLESHOOTING.md#setup).
