# Installed mods and the hero tags file

**Installed mods** is a box on **Build & install**, under **Game and tools**.
It lists every VPK in the game's `addons` folder, also the mods you got
elsewhere, and says what each one changes.

![Installed mods with this app's own files first and the map textures file's Details open](../images/handbook-installed-own-files.png)
*Installed mods: the app's own files first (here the items file and the map textures file), the map textures file's Details open.*

## Read the list

1. Click **Check installed mods**. Nothing is read before you click.
2. Each row shows:
   - **File**: the file name, its size and a thin bar of what takes the
     space. A mod made here whose textures are much larger than the hero's own
     says **Large textures**;
   - **Hero and your label**: the hero it changes and your own label. A mod
     with files the game uses for every hero is marked **Every hero**; a mod
     with an ability object the game's data names for other heroes too is
     marked **Also used** (see
     [Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero));
   - **What it changes**: for example "Character model · gun · 14 materials";
   - **State**: **Up to date**, **Needs an update for the current game**,
     **Rebuild needed** and the like.

   A mod made here that carries the hero's own model only to keep its cloth
   moving on the menu screens names it so. A line says when a game update
   changed that model or the hero's menu file such a mod carries: build it
   again and install it.
3. **Scan again** reads the folder again.

**Search hero, file or label…**, the hero buttons and the buttons **Made here**
and **From elsewhere** narrow the list. **Open the addons folder** opens the
folder in Windows.

## Details of a mod

Click **Details ▾** on a row. You see:

- which heroes it changes and how many files it has for each;
- **Size**: the total, and a bar split into textures, model, sounds,
  animations and other (see
  [The size of your mod](build-and-install.md#the-size-of-your-mod));
- whether this app made it, from which project (**Open its project** opens
  that project; **Show its project file** shows it in Windows);
- **Your label**: type a name such as "main skin" (up to 80 characters) and
  press Enter. The label stays with the file, even when it is renamed;
- **Same game files**: other mods that change the same files. Which one a
  match uses is not decided here.

**Show in folder** shows the file in Windows. To take a mod out, delete or move
its file in the `addons` folder.

## Update older mods

Mods built before the game update of October 16, 2026 show the camera turned
90 degrees in a match. Rows that need it say **Needs an update for the current
game**. Click **Update** on the row, or **Update … mod(s)** above the list. The
app fixes the hero models inside the file and keeps the previous file as a
backup. This works for mods from any tool. When some of the game's files cannot
be read at that moment, for example while Steam updates the game, the mod stays
as it is and the page says so. When only some of several mods could be updated,
the page names both groups with the reason.

## The shared hero tags file

Hero tags are the three short words under a hero's name on the hero select
screen (see [Select screen: Hero tags](hero-tags.md)). Several mods can change
them, but the game shows only one file's hero text. So the app writes the tag
words of all your mods from this app into one small file of its own, after
every install. The colors of the tags and ability icons you chose go into the
same file.

- It is listed first, as **This app's own file**, with the mark **All your
  mods**.
- It says what it holds: the tag words, the tag and icon colors and the name
  area, each with its heroes. **Details** lists them under **What it holds**,
  each hero with the mod it comes from.
- It has the lowest free number, so the game reads it before other mods.
- Deleting it by hand does no harm: the next install or **Rebuild** writes it
  again.

### When it no longer matches

When the app starts, and when Installed mods opens, the app checks the file
without changing it. If it no longer matches, a notice above the list and a
notification say why:

- **The hero tags file is out of date**: the game was updated, a mod with tag
  words was removed or switched off, or an install stopped halfway.
- **The hero tags file is missing or was changed**.
- **The hero tags file is switched off**: a mod manager switched it off. The app
  leaves it alone.

Click **Rebuild the tags file**. The row's **Rebuild** button does the same.
The app never rewrites the file by itself.

### Reset all to default

**Reset all to default…** in **Details** puts the game's own tag words and
colors back on this PC for every mod from this app. It asks twice, with how
many mods. Your projects keep their tags and colors, and a mod's tags and
colors come back when you install it again. A mod built by an earlier version of
the app keeps its own tag words until it is built again or removed. When no
file is left, the line above the list names the mods that were reset. While
the button is grayed, its hover text says why: no mod's tags or colors are in
force (and, when the file is missing or was changed, that **Rebuild the tags
file** writes it again), or another task is running.

A mod from elsewhere that changes the hero text does not show its text while
this file is installed. Its row says so. If such a mod has a lower number than
this file, the game reads its copy first: the tag words of your mods do not
show while it is installed (with the style files of the hero's name, the name
area). Both rows say so.

## The app's items file

Item icons and item names never go into a mod file. The app keeps the item
changes applied on this PC in one items file of its own, listed as **The app's
items file** (see [Extras: Items](items.md)). Its **Details** show a table:
each changed item, picture or name, the project it comes from and whether it
shows in the game. The same change from several projects (a copy of a
project) is one row naming them all. A project that is gone stays, marked.

- **Back to the game's own** takes one change back at once. Its project keeps
  it, marked as taken back, and applies it again only when you ask on its
  Items page.
- **Reset all to default…** asks twice, the second time with how many changes
  go. Then every change goes back to the game's own and the app removes the
  file. Your projects keep their changes, marked as taken back.
- **Apply item changes** writes the file again from the applied changes and
  the game as it is now.
- **Make an item pack…** saves every applied change as one mod file to give
  away, with the pictures and names, or **Pictures only**. Name it
  `pakNN_dir.vpk` with a two-digit number. On another PC it is an ordinary
  mod: the app there never changes or removes it.

A file from elsewhere that holds the same item files is named under the table;
the app never touches it.

After a game update, a changed picture keeps replacing its item as long as
the game keeps that item's picture; an item the game adds shows the game's own
picture; a picture whose item is gone no longer shows. The names in the items
file are the game's list as it was when the file was written: after an update
that adds or renames items, a notice says the file is out of date, and **Apply
item changes** brings it up to date. The app never rewrites it by itself. An
item pack you gave away cannot bring itself up to date: make it again.

### After updating from version 0.14.6

Mods built by 0.14.6 or earlier carry their own copy of the hero text. The
first time this version starts and finds such mods, one notice shows, **Hero
tags: one file now**. It names those mods and says whose tag words do not show
today. **Rebuild the tags file** writes the shared file in front of them (only
when a number is free in front of them), and **Open Installed mods** opens this
list. Nothing in the `addons` folder changes until you click, or until your
next install. The notice shows only once on this PC.

## The app's map textures file

Map textures never go into a mod file either. The app keeps the map texture
changes applied on this PC in one map textures file of its own, listed as
**The app's map textures file** (see [Extras: Map textures](map-textures.md)).
Its **Details** show a table: each changed picture, where it hangs, the
project it comes from, its size and whether it shows in the game. The same
change from several projects is one row naming them all.

- **Use the game's own** takes one change back at once. Its project keeps it,
  marked as taken back, and applies it again only when you ask on its Map
  textures tab.
- **Reset all to default…** asks twice, the second time with how many
  pictures go. Then every changed picture goes back to the game's own and the
  app removes the file. Your projects keep their changes, marked as taken
  back.
- **Apply map texture changes** writes the file again from the applied changes
  and the game as it is now.
- **Make a map texture pack…** saves every applied change as one mod file to
  give away, as large as the map textures file. Name it `pakNN_dir.vpk` with a
  two-digit number.

A file from elsewhere that changes some of the same map pictures is named
under the table; the app never touches it.

The file holds each changed picture's whole sheet as the game had it. After a
game update that changes such a sheet, a notice says so. When the app knows the
new sheet, **Apply map texture changes** paints your pictures on it again. A
sheet the app does not know yet is left out of the file: its pictures show the
game's own until a version of the app knows it.
The app never rewrites the file by itself. A map texture pack you gave away
cannot bring itself up to date: make it again after a game update.

> **If it goes wrong**
>
> - See [Hero tags do not show](../TROUBLESHOOTING.md#hero-tags-do-not-show).
> - The camera is sideways: see
>   [the camera fix](../TROUBLESHOOTING.md#the-camera-is-sideways-or-too-low-with-a-model-mod-game-update-of-october-16-2026).
