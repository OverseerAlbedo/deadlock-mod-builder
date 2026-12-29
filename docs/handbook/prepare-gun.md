# Prepare model: Gun

Every Deadlock hero holds a gun. If your model has a gun too, this tab puts it
in the hero's hand. The same choices are on
[Step 3: Appearance & weapons](appearance-and-weapons.md) → **Gun**.

![Prepare model on the Gun tab with the Gun fit view](../images/handbook-prepare-gun.png)
*The Gun tab: the gun in the hand over the hero's own, the colored arrows to drag it, the buttons under the view and the three choices.*

## What should your character hold?

Choose one:

- **Use my gun instead of …'s** (recommended): your gun is fitted to the
  hero's grip, barrel and size. Shots and muzzle flashes still come from the
  hero's gun, so this fit matters.
- **Keep …'s gun**: your gun is left out; the hero keeps its own.
- **Keep my gun in the hand as an accessory**: the hero's gun stays too, so the
  character holds both.

For a hero with two guns, **Hands** says which gun goes in which hand. **Swap
hands** swaps them.

## Fit the gun

The **Gun fit** view shows your gun over the hero's own. Look at it from a few
sides: **Angled**, **Front**, **Side** and **Top**.

If the gun sits a little off, drag one of the three colored arrows on it:
forward, up or right. The gun follows in steps of 0.25 inches and a read-out
shows the change. One drag is one Undo step, and Esc during a drag puts the gun
back.

The buttons under the view do the same and more, each with its current value:

- **Flip direction**: the gun points backwards. Use this first.
- **Turn ⟲ 90°** and **Turn ⟳ 90°**: a quarter turn.
- **Smaller** and **Bigger**.
- **Tilt up 5°**, **Tilt down 5°**, **Aim left 5°**, **Aim right 5°**,
  **Roll ⟲ 5°**, **Roll ⟳ 5°**: small turns.
- **◀ Back**, **Forward ▶**, **▲ Up**, **▼ Down**, **Left**, **Right**: small
  moves.
- **Reset**: back to the automatic fit.

The adjustments are kept for the next conversion. If an earlier version put
your gun upside down and you turned it over here by hand (Turn 90° twice),
click **Reset**: the automatic fit now keeps its top up.

## A gun from another file

If your gun is in a separate file, choose it in **Gun from another file
(optional)**. Then click **Load the gun from this file**. A file with two guns
gives one for each hand. The file itself is never changed.

## Advanced gun settings

Usually you leave these alone:

- **Gun size**: match the original gun's size (recommended), or keep your gun's
  size next to your character.
- **Gun skinning**: how the gun is fixed to the hand.
- **Join each gun's parts into one mesh**: faster builds; leave it on.

**Exact numbers** has fields for the same adjustments, grouped as **Move**,
**Turn** and **Size and direction**.

## Heroes without a gun in their model

Some heroes have no gun mesh in their model. The choice of replacing the gun in
the model then says "Not available" and why:

- The hero's model has no gun mesh of its own. When the hero's gun is a
  separate model in the game, the app makes that model from your gun and
  builds it into the same mod. The tab says so.
- The hero's gun is part of the hero's body mesh. There is no separate
  gun to fit yours to. The build keeps that gun beside your model; you can
  switch it off on Mesh mapping (see
  [The hero's own pieces](mesh-mapping.md#the-heros-own-pieces)).

> **If it goes wrong**
>
> - The gun points backwards or is upside down: see
>   [Guns](../TROUBLESHOOTING.md#guns).
> - The full details are in the guide's
>   [Guns](../MODEL_PREPARATION.md#guns) section.
