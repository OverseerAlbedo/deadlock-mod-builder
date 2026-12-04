# Extras: Colors

The **Colors** tab recolors materials: the hero's own, or your replacement
model's. You click a color on the character and choose its new color.

The badge at the top says which: **Game hero** (no replacement model) or
**Your model**.

![The Colors tab with one color range recolored on the character](../images/handbook-colors.png)
*Colors: one color range of a material recolored, shown at once on the character.*

## Recolor a part

1. On **Extras**, open **Colors**.
2. Click a part of the character, or a material in the **Materials** list.
3. Open **Recolor parts** and click **Add color range**.
4. Click the color you want to change, on the character or on the image.
5. Choose its new color. Click **Done**.
6. Choose **This part only** or **Everywhere this color**.

Up to 8 color ranges per material. **Fine-tune this range** sets exactly which
colors it picks and how much they change.

Black, grey and white spots cannot be picked: use **Whole material** or
**Tint** for them.

## Whole material

**Hue shift**, **Saturation** and **Brightness** change every color of the
material. For black clothes, set **Brightness** to 0 %.

## Tint

**Tint** is the color the game multiplies the material by. **Back to the
original tint** takes it back.

## See the result

- **Character** or **Texture**: the model, or the flat image.
- **Colors shown**: **Game** (or **Original**) or **Yours**.
- **Undo**, **Redo** and **Reset all colors…** are at the top.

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
