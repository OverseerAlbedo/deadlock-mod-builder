# Step 4: Mesh mapping

A hero is made of parts (the game calls them render nodes): the body, the head,
the gun, sometimes a backpack. Your model is made of meshes, named the way
you named them (Body, Face, Hair). This step says which of your meshes each
part of the hero shows in game.

![Mesh mapping with the in-game preview and the lanes of the hero's parts](../images/handbook-mesh-mapping.png)
*Mesh mapping after Apply suggested mapping: the preview on the left, the hero's parts in their lanes, and one part open under them.*

## First time on this page

1. Click **Analyze →**. The app compares your prepared model with the hero's
   model and lists the hero's parts. Nothing runs until you click.
2. Click **Apply suggested mapping**. It puts every one of your meshes on the
   hero's main body part, keeps the hero's gun and the things the hero carries,
   and switches off the hero's other parts. It never removes or replaces what a
   part shows; where the main body part already shows your meshes, it adds the
   meshes that no part shows. **What the suggestion does** lists it part by
   part.
3. Click **Show my model** to see the result on the left.
4. Click **Analyze and continue →**. It analyzes again if needed and goes on to
   [Step 5: Physics & preview](physics-and-preview.md).

## Reading the page

**Parts of …** has one card per part of the hero. The cards stand in lanes by
what the game will show:

- **Needs a choice**: a part still without a choice.
- **Your meshes**: parts that show your model.
- **Kept from …**: the hero's own parts that stay.
- **Switched off**: parts that show nothing.

**Not shown in game**, under the lanes, holds your meshes no part uses. Its
button adds them to the main part. A mesh marked **plain shell** has no image
and no UV map: the button leaves it out while others stand beside it, and adds
it when only such meshes are left.

Click a lane's name to see that lane alone; **Find a part…** searches the names
of the hero's parts and of your meshes. Point at a card to light its parts in
the preview; click a part there to find its card. **Worth a look**, when it
shows, names what may look wrong in the game.

## Changing a part by hand

Each card has three small buttons: **Yours**, **Keep** and **Off**. Click a card
to open the part under the lanes, where its **Action** has the same three
choices in full:

- **Map replacement meshes** (Yours): show your meshes. Tick every mesh the
  part should show.
- **Keep original** (Keep): keep the hero's own part.
- **Disable** (Off): show nothing there.

Changes show in the preview at once. No Analyze is needed to see them.

## The hero's own pieces

On some heroes the gun or another piece is part of the body. When such a part is
open, **The hero's own pieces in this part** lists them, each with a **Keep**
switch. Weapons, and pieces the hero holds in a hand, are kept by default and
marked **weapon** or **held**. The preview draws kept pieces in the color of
kept parts.

Turning **Keep** on shows the piece at once, without Analyze. While a piece is
kept, the page loads the hero's own parts by itself, whatever **Load 3D
previews automatically** says; a load that fails waits for **Try again**.

Under the hero's gun kept with **Keep original**, the same list shows the
gun's own pieces (a hose, a strap), folded with its count while all are kept.
Every piece is kept by default; a piece that hangs on the body is marked
**hangs on the body**. Turning **Keep** off leaves that piece out of the gun
in every detail level once you analyze and build; the preview still draws the
whole gun.

## Your model's separate parts

A mesh of your model can hold parts that are not connected to its body: an
ornament on the back, a cape, a hat. In the open part that shows the mesh,
**Your model's separate parts** lists them (folded, with their count, while all
are kept), named by their materials and largest first, each with a **Keep**
switch. Turn **Keep** off to leave a part out of the mod: it goes from the
preview at once, and Analyze and the build leave it out at every detail level.
Point at a part to light it in the preview. Tiny bits are not listed and always
stay.

On Doorman, the page also shows the choice for his reload door (see
[Objects](objects.md#doormans-reload-door)).

## Detail levels

Far from the camera the game draws simpler versions of a model. **LOD
strategy** under **Detail levels** says what to show there. The suggestion
picks one for you; tick **I have reviewed the detail levels** if the build asks
you to. The list on **Build & install** has the same tick in its detail-level
item: ticking either one ticks both.

> **If it goes wrong**
>
> - Part of your model is missing in game: look under **Not shown in game** and
>   add those meshes.
> - The hero's own gun shows beside yours: turn its **Keep** switch off.
> - A piece of your own model you do not want shows in game: turn its **Keep**
>   switch off under **Your model's separate parts**.
> - Moving parts need this step before they can swing; see
>   [Moving parts do not move](../TROUBLESHOOTING.md#moving-parts-do-not-move).
