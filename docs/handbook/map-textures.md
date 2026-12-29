# Extras: Map textures

The **Map textures** tab replaces pictures of the map itself: the pictures in
the hideout, and the posters, ads and banners of the match map. Each entry is
one picture, named by where it hangs.

The map is the same in every match and in the hideout, so a change shows there
on any hero, for whoever plays on this PC: the chosen picture carries the mark
**Every match** (see
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero)).
Other players see the game's own pictures. Map textures never go into a mod
file: the app applies them on this PC in one map textures file of its own (see
[Apply map texture changes](#apply-map-texture-changes)).

The first time, the tab is grayed under a notice that says so. Click **Turn on
map texture changes** once: the notice is not shown again on this PC
(**Settings → Show these notices again** shows it once more). A project that
already has map texture changes opens without the notice and keeps them.

## Replace a map picture

1. On **Extras**, open **Map textures**.
2. Pick a group with the buttons above the list: **All**, **Hideout
   pictures**, **Match map** or **Changed only**. Or search with **Search pictures, rooms or
   districts…**.
3. Click the entry. The panel on the left shows the game's picture, the
   frame's shape and where it hangs.
4. Click **Replace…** and choose a PNG or JPEG picture.
5. Choose how your picture fills the frame: **Fit** (all of it shows, with
   black bars), **Fill** (fills the frame and cuts off what is outside) or
   **Stretch** (fills the frame, squeezed to its shape). The two previews show
   the game's picture and yours.

![The Map textures tab with one hideout picture replaced](../images/handbook-map-textures.png)
*Map textures: one hideout picture given a new picture, the game's and yours side by side, and Fit, Fill and Stretch under them.*

**Use the game's own** takes your picture out of the project.

Good to know:

- Some pictures hang in several places; one change shows in all of them. The
  entry says where.
- A few entries carry a note under them: a picture the game repeats side by
  side, one that lies flat, one some places show mirrored, or one of the
  stickers the game picks from. The note says what that means for your
  picture.
- **More kinds exist: not in this version** at the end of the list counts the
  pictures this version does not offer yet.

## Sizes

The game keeps many map pictures together on one large picture sheet. A
changed picture is written with its whole sheet, as large as the game's own:
each entry shows that size, and **+0 MB** when its sheet is already changed.
The bar above the list shows how large the map textures file will be after
applying, and a notice says so when it grows above 250 MB.

## Apply map texture changes

Your map texture changes stay in your project. They reach the game when you
click **Apply map texture changes** above the list, or when you install the
project. The app keeps the changes of all your projects in one map textures
file in the game's `addons` folder; no hero mod is built again for it. When two
projects change the same picture, the one applied later shows.

- The bar says how many changes of this project are not applied yet.
- A change taken back on **Installed mods** stays out until you click **Apply
  them again** here.

**Installed mods** lists the map textures file with every applied change and
the project it comes from, with **Use the game's own**, **Reset all to
default…** and **Make a map texture pack…** to give the changes away (see
[Installed mods](installed-mods.md)).

> **If it goes wrong**
>
> - The map textures file is missing, changed or out of date: Installed mods
>   says so, and **Apply map texture changes** writes it again.
> - A game update changed a picture sheet: a notice says so. When the app knows
>   the new sheet, **Apply map texture changes** paints your pictures on it
>   again. A sheet the app does not know yet is left out of the file and its
>   entries are locked: its pictures show the game's own until a version of the
>   app knows it.
> - An entry says **File not found**: your picture was moved, renamed or
>   deleted. Put it back or choose it again.
