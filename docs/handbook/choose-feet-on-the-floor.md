# Which choice: Feet on the floor

**Feet on the floor** is on **Prepare model → Fit & review → Feet**. Your
character's shoes are rarely as tall as the hero's feet. This choice decides
how the soles reach the floor.

After preparing, the page reports how far the soles were from the floor.

## The short answer

- When **Leg joints** puts the legs on the hero's joints, take **Shorten the
  shins**. It is the default there when your model has its own skeleton
  (not with a tested cloth setup for the hero).
- Otherwise start with **Line up the ankles**. If shoes reach below the floor
  or float, try **Shorten or lengthen the legs**.

The card marked **default** is the one used when you choose nothing.

![Fit & review with the Feet group open](../images/handbook-choose-feet.png)
*Feet on the floor: with the legs on the hero's joints, Shorten the shins is the default.*

## The four ways

### Line up the ankles

Your model's ankles go where the hero's are, as in earlier versions. Feet taller
than the hero's (heels, thick soles) then reach below the floor; shorter ones
float a little.

### Shorten the shins

Only the shins get shorter (or longer) so the soles touch the floor. The hips
and knees stay on the hero's joints, and each foot turns about your model's own
ankle.

It is offered only when Leg joints puts the legs on the hero's joints, with
**Preserve source proportions** and a model that has its own skeleton.

### Shorten or lengthen the legs

Everything below the hips is scaled up or down so the soles touch the floor.
The hips, body and arms stay on the hero's joints, but the knees and ankles move
off the hero's, so the ankles can move a little oddly.

### Move the whole character up or down

The whole model moves up or down until the soles touch the floor. Nothing is
stretched, but the body, arms and hands sit that much off the hero's joints, and
so does the gun.

## Which ways go together

| Leg joints | Feet on the floor ways offered |
| --- | --- |
| Puts the legs on the hero's joints | **Line up the ankles**, **Shorten the shins** |
| Any other choice | **Line up the ankles**, **Shorten or lengthen the legs**, **Move the whole character up or down** |

If a project has a way that no longer goes with its Leg joints, the page says
so. It keeps building as it is; choose another Feet on the floor way before you
prepare it again.

## Turn the feet toward the hero's

The switch **Turn the feet toward the hero's (recommended)** shows with
Preserve source proportions. The hero's animations are made for feet that
point a little outward, so each foot is turned two thirds of the way toward the
hero's. Leave it on. Off keeps your model's own foot direction; the soles can
then look turned inward when the legs move.

> **If it goes wrong**
>
> - See [Knees stretch or the feet sit in the floor](../TROUBLESHOOTING.md#knees-stretch-or-the-feet-sit-in-the-floor).
> - The long explanation is in the guide's
>   [Feet on the floor](../MODEL_PREPARATION.md#feet-on-the-floor) section.
