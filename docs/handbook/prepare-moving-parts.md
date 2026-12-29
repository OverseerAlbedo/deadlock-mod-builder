# Prepare model: Moving parts

Hair, skirts, capes, tails and ribbons can swing in the game. For that, the
app must keep the bones your model has for them. This tab decides which ones
are kept. It shows only for a model with a skeleton (a rigged model).

Changes here apply the next time you click **Prepare model**. How the parts
move is set later, on [Step 5: Physics & preview](physics-and-preview.md).

![Prepare model on the Moving parts tab](../images/handbook-prepare-moving-parts.png)
*Moving parts on Prepare model: Keep existing physics bones on, one detected group kept and labeled on the model.*

## The switches

- **Keep existing physics bones (rig only)**: keeps the hair, cloth and tail
  bones of your model's rig. Leave it on. It is grayed when the check found
  none.
- **Automatically add hair, cloth and tail motion when using the prepared
  model**: the build picks a movement for each part. You set the amounts on
  Physics & preview.
- **Keep or add breast bones (for breast motion)**: keeps your model's breast
  bones, or adds two where the chest has breasts. If none were found, click
  **Inspect again to add breast bones**. Off for a new model unless
  **Settings → General → Breast motion for new models** is on. A line under it
  says **Chest pair found** in green or **No chest pair found** in red.
- **Keep butt bones (for butt motion)**: shows only when your model has them.
  Off by default.

## The groups

A group is one moving part: a hair strand, a skirt panel, a tail. Under
**Detected groups** each group has a tick box, its first bone and the body bone
it hangs from.

- **Keep all detected groups** ticks every group.
- **Clear group selection** unticks them all.
- **Families of groups** gathers many groups with one name on one bone (for
  example 12 skirt strips) with **Tick all** and **Untick all**.

When the app finds parts that your saved project does not have yet, the tab says
how many. **Prepare model** adds them, or **Add now** does it at once. A part you
untick stays off.

There is a limit on kept bones and groups. The counters **Kept bones** and
**Kept groups** show how many you use. When you are over the limit, untick some
groups.

## When a saved group is gone

If you changed your model file, a saved group may no longer be found. The page
says "A saved group is no longer detected". Click **Use the detected groups**
to keep the groups found now, the new ones included.

## Gun charms

Small parts that hang from your gun (a charm, a tassel) are named under
**Gun charms**. They follow the hand with the gun and get a light swing. You
switch them on or off on Physics & preview.

> **If it goes wrong**
>
> - Parts do not move in game: see
>   [Moving parts do not move](../TROUBLESHOOTING.md#moving-parts-do-not-move).
> - Which part type to choose: see
>   [Which choice: Moving parts and cloth](choose-moving-parts.md).
