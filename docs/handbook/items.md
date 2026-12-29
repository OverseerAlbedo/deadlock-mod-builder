# Extras: Items

The **Items** tab gives the shop's items new icons and new names.

Item icons and names are the same for every hero, so every hero sees your
changes: the chosen item's icon and name carry the mark **Every hero** (see
[Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero)).
They never go into your mod file: the app applies them on this PC in one items
file of its own (see [Apply item changes](#apply-item-changes)).

The first time, the tab is grayed under a notice that says so. Click **Turn on
item changes** once: the notice is not shown again on this PC (**Settings →
Show these notices again** shows it once more). A project that already has
item changes opens without the notice and keeps them.

![The Items tab on Spirit with one item given a new icon](../images/handbook-items.png)
*Items, Spirit: one item chosen, its game icon beside the new one, and the field with its name; above, the Apply item changes bar.*

## Give an item a new icon

1. On **Extras**, open **Items**.
2. Pick a category: **Weapon**, **Vitality**, **Spirit**, **Legendary** or
   **Misc**. Or search with **Search items by new or game name…**.
3. Click the item. It opens on the left, beside the list.
4. Drop a PNG or JPG there, or click **Choose file**. A square picture works
   best.

## Rename an item

1. Click the item.
2. Type the new name in the field that holds the item's name (up to 32
   characters).
3. Press Enter or click **Save**. **Use the game's name** takes it back.

Good to know:

- The shop sorts items by name, so a renamed item moves.
- Some characters are not allowed: `" \ < > { } %`, and a name cannot start
  with `#`.
- After a game update that adds items, apply the item changes again (see
  below). Until then the new items show without a name.

## Apply item changes

Your item changes stay in your project. They reach the game when you click
**Apply item changes** above the items, or when you install the project. The
app keeps the changes of all your projects in one items file in the game's
`addons` folder; no hero mod is built again for it. When two projects change
the same item, the one applied later shows.

- The bar says how many changes of this project are not applied yet.
- A change taken back on **Installed mods** stays out until you click **Apply
  it again** here.
- A mod of this project built by an earlier version, with its item changes
  inside, keeps working; its next build and install moves them into the items
  file. The page says so.

**Installed mods** lists the items file with every applied change and the
project it comes from, with **Back to the game's own**, **Reset all to
default…** and **Make an item pack…** to give the changes away (see
[Installed mods](installed-mods.md)).

## Items the game switched off

Items marked **Switched off in the game** are not in the shop now. You can
still give them an icon; it shows if the item comes back.

**Changed only** shows only what you changed. **Remove all…** removes every
new icon and name.

> **If it goes wrong**
>
> - A name is refused: the message says which rule it breaks. A seasonal item
>   keeps the game's name; only its picture can be replaced.
> - An item says **File not found**, **Not a picture** or **Changed by a game
>   update**: see [When a change needs you](extras.md#when-a-change-needs-you).
> - The guide has more in [Item icons](../MODEL_PREPARATION.md#item-icons) and
>   [Item names](../MODEL_PREPARATION.md#item-names).
