# Select screen: Hero tags

Hero tags are the three short words under the hero's name on the hero select
screen. The card **Hero tags** (part 4 of the [Select screen](select-screen.md)
page) changes them.

![The Hero tags card with Tag 1 changed](../images/handbook-hero-tags.png)
*Hero tags: Tag 1 changed, Tag 2 and Tag 3 showing the game's words faded, the Colors rows under them.*

The first time, the card is greyed under a notice that says where the tags go
(a file of the app's own, not your mod's file) and how to undo them. Click
**Turn on hero tags** once: the notice is not shown again on this PC.
**Settings → Show these notices again** shows it once more. A project that
already has tag words or colors opens without the notice and keeps them.

## Change the words

1. Open **Select screen** and find the card **Hero tags**.
2. Type in **Tag 1**, **Tag 2** or **Tag 3**. The game's own word shows faded
   in an empty field (in the Chinese interface, the game's Chinese tag, with
   the spaces the game puts between its characters).
3. Click **Save** (or press Enter). **Cancel** (or Esc) takes back what you
   typed.

**Use the game's text** empties a field, so the game's word is used again.

Rules for a tag:

- up to 24 characters (the counter on the right shows how many);
- one line;
- not these characters: `" \ < > { } %`;
- it cannot start with `#`.

The same words are used for every language of the game.

## Change the colors

Under **Colors** the card has three rows: **Tag background** (the boxes of
the tags), **Tag words** and **Ability icons** (the circles under the tags).
Each row shows the game's color beside yours.

1. Click a row's color to open the color picker under it, and choose a color.
   The row then says **Yours**.
2. **Game color** puts the game's color back.

A plain notice says when the tag words may be hard to read on the
background; nothing is blocked. When another mod's colors for this hero were
installed later, the card names it: its colors show. Like the tag words, the
colors are applied by the app on your PC when it installs your mods; a mod
file you give to someone else does not carry them.

**Reset to default…** puts every tag word and color of this project back to
the game's in one step, after one question (Undo brings them back); the game
shows its own again after the next install of this mod.

## The shared hero tags file

The game shows only one file's hero text. So the app writes the tag words of
all your mods from this app into one shared file, after every install. Two mods
for different heroes both show their tags. For the same hero, the mod
installed last wins.

When that file no longer matches, a line on this card says so, with **Rebuild
the tags file**. See
[Installed mods and the hero tags file](installed-mods.md).

**Reset all to default…** on Installed mods puts the game's own tags and colors
back for every mod; your project keeps its rows. While this project's installed
mod is reset, a line on this card says so. Installing the mod again applies its
tags and colors.

Tag words are added by the app when it installs your mods on your PC. This is
what the mark **All your mods** means (see
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero)).

## After a game update

When Installed mods says the hero tags file is out of date, click **Rebuild the
tags file** there. Installing a mod writes the file again too.

> **If it goes wrong**
>
> - See [Hero tags do not show](../TROUBLESHOOTING.md#hero-tags-do-not-show).
> - If the card says the tags are not known, the game's hero text was not
>   found: check the **Deadlock installation** path in
>   [Settings: Folders and tools](folders-and-tools.md).
