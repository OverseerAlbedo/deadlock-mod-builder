# Extras: Objects

Some abilities place or throw an object: a turret, a wall, a door, a trap. The
**Objects** tab puts your own model in its place. When the object appears, how
it moves and what it hits stay the game's.

![The Objects tab with one object replaced and the view on Both](../images/handbook-objects.png)
*Objects: one object replaced; Both shows yours solid and the game's faint with dashed edges.*

## Replace an object

1. On **Extras**, open **Objects**. The hero's objects are read from the game.
2. Click an object in the list. Its kind is under its name, for example
   "Simple object" or "Animated object".
3. Click **Show this object** to see it in 3D.
4. Under **Your object**, click **Choose file…** and pick a Blender, FBX, GLB
   or glTF file. The app prepares it.
5. Under **Fit**, choose **Size** (**Match the game's object** or **Keep my
   size**), **Adjust size**, **Stands on** and the turn buttons.
6. Switch the view between **The game's**, **Yours** and **Both**.

## Collision

**Collision shown** draws the game's collision as amber dashes. Keep your
object close to it, or players are stopped by something they cannot see.

## Objects that move

For an animated object, choose **How your model moves**:

- **In one piece**: the whole model follows the main part.
- **By parts**: each separate object of your file follows a moving part. Pick
  which in **Follows**.

Play the object's animation with **Play** and the **Time** slider.

## Doorman's reload door

At a reload, and at a parry, Doorman opens a little door with a glowing
outline. With your own model, **Reload door** on the Objects tab chooses what
shows there:

- **Left out**: nothing, and no outline. This is the default, also for a
  project saved before this choice.
- **The game's door**: the whole door, with its outline.
- **Your own object**: click **Choose file…** and pick a Blender, FBX, GLB or
  glTF file. It is fitted to the door's size; **Size**, **Adjust size** and
  the turn buttons change the fit. The outline is left out, because it traces
  the game's door.

![The Reload door card on Doorman's Objects tab](../images/handbook-reload-door.png)
*Objects on Doorman: the Reload door card under the list, with Left out, The game's door and Your own object.*

Your object is one rigid piece: it grows in and goes with the door, but it
does not swing open like the door.

The same object stands in at the parry.

**Mesh mapping** shows the same choice, and **Analyze** sets the door's rows
from it, also after a change by hand.

## Good to know

- Up to 32 objects can be replaced.
- Objects marked **Not offered yet** cannot be replaced yet; the reason is
  given.
- An object used by other heroes is marked **Also used**, with their names: it
  changes for them too.
- Plain shapes many heroes share are never listed.
- **Include in build** pauses one object.

> **If it goes wrong**
>
> - The guide has more in [Ability objects](../MODEL_PREPARATION.md#ability-objects).
