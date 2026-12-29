# Extras: Colors

The **Colors** tab recolors materials: the hero's own, or your replacement
model's. You point at a color on the character, click it and choose its new
color.

The badge at the top says which: **Game hero** (no replacement model) or
**Your model**. The character is on the left, the list **Materials** beside it
and the color controls on the right.

![The Colors tab with one color range recolored on the character](../images/handbook-colors.png)
*Colors: one color range of a material recolored, shown at once on the character.*

## Recolor a part

1. On **Extras**, open **Colors**. The character is ready at once, before any
   material is chosen. With a material chosen, it is ready while that
   material's **Recolor parts** tab is open.
2. Point at the character. What a click would recolor lights up, and a note at
   the pointer says what it is.
3. Click it. This works on every material: the one you clicked becomes the
   chosen material.
4. Choose **This part only** or **Everywhere this color**.
5. Choose its new color in the color square. Click **Done**, or press Enter.
   Esc cancels.

On **Texture** the same works on the flat image: what a click would recolor is
outlined.

Up to 8 color ranges per material. **Fine-tune this range** sets exactly which
colors it picks and how much they change. **Set a range by hand** adds a range
you set yourself.

A black, gray or white spot has no hue of its own, so it is given the new
color. A material whose image is one flat color has no color to pick out: use
**Whole material** or **Tint** for it.

## Whole material

**Recolor parts**, **Whole material** and **Tint** are the three tabs of a
material. Each says in one line what it does now.

**Hue shift**, **Saturation** and **Brightness** change every color of the
material. For black clothes, set **Brightness** to 0%.

## Tint

**Tint** is the color the game multiplies the material by. **Back to the
original tint** takes it back.

## See the result

- **Character** or **Texture**: the model, or the flat image.
- **Game** (or **Original**) or **Yours**: whose colors the character shows.
- **Undo**, **Redo** and **Reset all colors…** are in the row above the
  character.

## Good to know

- Only changed materials go into the mod. The game's files stay unchanged.
- A material other game models use too is marked **Also used**, with their
  names. It is recolored only when you tick **Recolor everywhere it is used**,
  and then they change as well (see
  [Changes that reach beyond the hero](build-and-install.md#changes-that-reach-beyond-the-hero)).
- With a replacement model, the colors are the same as **Appearance & weapons
  → Materials → Changes on top**.

> **If it goes wrong**
>
> - The guide has more in [Colors](../MODEL_PREPARATION.md#colors).
> - A color range that picks nothing stops the build; remove it or pick again.
> - A material says **Changed by a game update**: check your color on it, then
>   click **Keep my color** or reset it.
