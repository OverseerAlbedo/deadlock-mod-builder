# Physics & preview: Moving parts

The **Moving parts** tab lists every part of your model that can move. The app
picks a type and a movement for each. Change one when it guessed wrong. It
works with **Automatic secondary motion**.

![The Moving parts tab with one part's bones open and one bone left out](../images/handbook-physics-moving-parts.png)
*Moving parts: one part's Bones open, one bone unticked and moving with the bone above it.*

## The list

Each row is one part, with:

- a tick: untick it to leave the part out;
- its bones and the body bone it hangs from ("… bones · hangs from …");
- why the app chose its type;
- **Part type**: what kind of part it is;
- **Movement**: how it moves.

The boxes **All**, **Changed** and **Not simulated** above the list choose which
parts it shows. **Find a part…** searches by name.

## Leave out one bone

A part of two or more bones has a **Bones ▾** button. It opens the part's
bones, one tick each.

- Untick a bone to leave it out. It then moves with the bone above it, and the
  bones below it keep moving. The row says "left out: moves with …".
- The first bone cannot be unticked: untick the whole part instead.
- The part's row then says how many bones are left out ("1 of 5 bones left
  out").

Use it when one bone of a strand stops **Analyze**, or moves oddly, and the
rest should keep moving. The change applies at the next **Analyze** and
**Build**; you do not need to prepare the model again. If you prepare the
model again and a left-out bone is no longer in its part, Analyze says so and
ignores it.

## Part type

| Part type | For |
| --- | --- |
| **Hair** | hair strands, ponytails, braids |
| **Streamer / ribbon** | long thin ribbons and straps |
| **Tail** | tails |
| **Ear** | animal ears |
| **Cloth** | skirt panels, coat tails, short cloth |
| **Long skirt** | long skirts, and capes and cloaks that hang from the chest |
| **Sheet (cloth of many bones)** | cloth made of many bones side by side, which swings as one piece |
| **Accessory** | small things that dangle |
| **Breast (gentle spring)** | breast bones; they move only with **Breast motion** on (Fine-tune), and stay still while it is off |
| **Butt (small bounce)** | butt bones |
| **Charm (light swing)** | charms on the gun |
| **Rigid — follows its bone** | parts that should not swing at all |

**Automatic — …** keeps the app's own choice. A part set to Rigid shows **Not
simulated**.

## Movement

- **Automatic for this part**
- **Balanced**
- **Stiffer**
- **More movement**

The **Fine-tune** sliders then apply on top, to every part of the same type.

## Your model's own spring settings

A MikuMikuDance or VRM model can carry its own spring settings. The tick
**Start from your model's own … spring settings** uses them as the starting
point.

## Nothing in the list

"Nothing to list yet: the prepared model keeps no moving parts." means
the moving-part bones were not kept. On **Prepare model → Moving parts**, turn
on **Keep existing physics bones (rig only)**, then click **Prepare model**
again.

## The Tested cloth setup tab

For **Replacement cloth setup** only. It uses a tested hair and cloth setup
made for your model (**Use tested hair and cloth physics**). The build checks
that its bones match before installing. Most projects do not need it.

> **If it goes wrong**
>
> - See [Moving parts do not move](../TROUBLESHOOTING.md#moving-parts-do-not-move).
> - Which type to choose: [Which choice: Moving parts and cloth](choose-moving-parts.md).
