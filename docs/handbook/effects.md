# Extras: Effects

The **Effects** tab gives the hero's ability and weapon effects new colors.
The game's own effect files stay unchanged; only the effects you change go into
the mod.

![The Effects tab in Edit colors with Compare on](../images/handbook-effects.png)
*Effects, Edit colors: Compare plays the game's effect beside yours, recolored with a preset.*

## Recolor an effect (Simple)

1. On **Extras**, open **Effects**. Keep **Edit colors** chosen at the top.
   The moving preview is on the left and the list beside it; the colors are on
   the right, or below the preview in a narrower window.
2. Pick an effect in the list. Effects are grouped by ability, including the
   effects the hero's abilities play on the hero; the boxes **Ability**,
   **Weapon** and **Hero** above the list show only those.
3. Keep **Simple** chosen, not **Advanced**, at the top of the colors.
4. Click a color preset (**Red**, **Orange**, **Yellow**, **Green**, **Teal**,
   **Blue**, **Neon purple**, **Pink**, **White**), or pick any color in the
   color square under **Or pick any color**. The effect's main color becomes
   yours; the others follow.
5. Under **Shape and strength**, change **Size**, **Brightness** or
   **Opacity** if you like.
6. Watch the moving preview. **Compare with the game effect** shows the game's
   effect beside yours.

## Advanced

**Advanced** gives exact numbers and more control:

- **Shift hue**, **Saturation** and **Brightness** for the whole effect;
- **Colors in this effect**: change one color only;
- a tick per part: untick a part to keep its game colors; **Hide this part**
  hides it;
- **This part**: **Tint**, **Size**, **Opacity** and **Light brightness** for
  one part.

## The moving preview

- **Play**, **Pause**, **Play again**, **Loop** and **Speed**.
- **Background**: black or slate. **View brightness** and **Frame rate** change
  only the view, never the mod.
- Drag to turn, scroll to zoom. **Fit to effect** and **Reset view**.

The preview is close but not exact: there is no map lighting, and the effect
is not attached to the hero. Look at it in a match.

The game can update while **Effects** is open: the preview keeps none of its
files open. When the game's files change, the preview starts again and says so.

## Effects that would float

Some heroes play an effect all the time on a part of their body, such as smoke
from a censer or a glow round a keychain. When your model leaves that part
out, the effect would float where the part was. A note above the effect list
then names these effects and where they sit.

- **Hide them** hides them all in one click.
- **Show them again** takes that back.

When the hero's piece is kept beside your model (a weapon kept by default, or
a piece with its **Keep** switch on in Mesh mapping), its effects stay where
they belong and are not offered for hiding.

## Effects on a part the hero has

Some abilities draw their effects on a part of the hero, such as Deadman
Danny's jetpack: its fire while standing, its thrust while flying, the launch
while cooling down, the overheat fire, the lockout's smoke and sparks and the
burst on an air dash or a wall jump. With
a replacement model these are hidden in your mod by default. A box above the
effect list, **Jetpack effects**, shows each of them with its own switch.

- Switch on any effect to keep it as the game has it.
- **Turn all on** switches every one on; **Turn all off** hides them again.

When Mesh mapping keeps the jetpack (Danny's body part kept with **Keep
original**, or one of his jetpack pieces with its **Keep** switch on), the
effects start shown instead, and the box says so; switch off any effect to hide
it. A choice you made is kept either way.

The selected effect says **Hidden in your mod** while it is off; in Advanced
its parts say **Hidden**, and the moving preview plays it as your mod has it.
A project without a replacement model keeps these effects as the game has
them.

## Good to know

- Effects marked **Also used** are used in other places too: by other heroes,
  or by this hero's other effects, an item or other game data. Effects marked
  **Every hero** are used by every hero. The effect's details name the users
  under **Also used by**.
- A part outside the hero's own folders keeps the game's look until you tick
  it in Advanced. Its note says who else the game uses it for: other heroes,
  items (an item's effect shows on every hero who buys the item), other game
  effects, other game data such as a creature's, or that no other user is
  known.
- The list counts effects; the first number on the box **Effects** counts the
  files of **Replace a file**. An effect can carry more than one tag, so the
  tag numbers can add up to more than the list holds.
- **Reset effect** takes one effect back; **Reset all…** takes them all back.
- Up to 256 effects can be changed.
- **Replace a file** (at the top) replaces a whole compiled effect file
  instead.

> **If it goes wrong**
>
> - The guide has more in [Hero effects](../MODEL_PREPARATION.md#hero-effects).
> - A change is missing in game: see
>   [Extras or Select screen changes are missing in game](../TROUBLESHOOTING.md#extras-or-select-screen-changes-are-missing-in-game).
