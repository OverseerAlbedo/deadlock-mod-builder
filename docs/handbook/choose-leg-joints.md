# Which choice: Leg joints

**Leg joints** is on **Prepare model → Fit & review → Legs**. It decides where
your model's hips, knees and ankles go on the hero's skeleton. It is offered
only with **Model fitting → Preserve source proportions**; **Match hero
proportions** places the legs on the hero's joints by itself.

## The short answer

1. Keep the default, **As before (body placed by the pelvis bone)**.
2. If the knees stretch when the hero jumps or crouches, take **Hip joints,
   and legs on the hero's joints (no resizing)**.
3. Try the resizing choices only when neither suits your character.

**Check for problems** tells you when your model's pelvis bone sits away from
its hips, or when the hero's legs are much shorter than your model's while it
keeps **Your model's own arms**, and offers **Choose it in Fit & review → Legs**.
In the second case leave **Feet on the floor** at its default, **Shorten the
shins**: the knees stay on the hero's joints and the feet on the floor.

![Fit & review with the Legs group open and the five Leg joints cards](../images/handbook-choose-legs.png)
*Leg joints: the default and the recommended choice, and under Less used the three that are rarely needed.*

## The five choices

The first two are always in view; the other three are under **Less used**.

| Choice | What it does | Take it when |
| --- | --- | --- |
| **As before (body placed by the pelvis bone)** | Places the body by your model's pelvis bone. Nothing is resized. | It looks right (the default). |
| **Hip joints, and legs on the hero's joints (no resizing)** | Puts the hips, knees and ankles exactly on the hero's joints. Thighs and shins get the hero's lengths; their thickness stays. | Knees stretch in deep bends. |
| **Place the body by the hip joints** | Places and turns the body by its hip joints instead of the pelvis bone. Nothing is resized. | The body leans a little with the default. |
| **Hip joints, and resize the character to the hero's leg length** | Scales the whole character so its legs are as long as the hero's. | The other choices do not suit your character. |
| **Hip joints, resize, and legs on the hero's joints** | Scales as above and puts the legs on the hero's joints. | The other choices do not suit your character. |

## What each choice costs

- Choices that put the legs on the hero's joints make the knees bend where the
  hero's knees bend. The upper body keeps its size and moves a little relative
  to the hero, so hands and head can sit a little differently.
- Resizing makes the whole character smaller or larger, head and arms
  included. It can stretch the shoulders. Try it last.

## With Feet on the floor

The two choices that put the legs on the hero's joints go with **Feet on the
floor → Shorten the shins** (and **Line up the ankles**). The other Feet on the
floor ways would take the legs off the hero's joints again, so they are not
offered then. See [Which choice: Feet on the floor](choose-feet-on-the-floor.md).

## Smoother hips

Under the Leg joints cards is **Smoother hips when a thigh rises high**, marked
**recommended**. It keeps the shape of the top of the thigh by the hip when the
thigh is raised; without it, that part can stand out or dent in. It works with
either Model fitting choice, on a model with its own skeleton.

A model checked for the first time in a project, or a new model file in a
project that never had the choice, starts with it ticked. A project made with
an earlier version keeps it unticked, so its model is prepared as before: a
line under the box then says that it is recommended. Tick it and click
**Prepare model** again. The **Legs** box shows whether it is on, partly on or
off. Unticked, it stays unticked when the project is saved and opened again.

**Hip details** (closed at first) holds its three fixes and says how many are
on; the main box ticks or unticks all three:

- **Hip helper joints follow the thigh**: for models that have their own hip
  helper joints, hung from the pelvis or one joint below it (from a lower-body
  joint, as many MMD models have them).
- **Wider skin hand-over from hips to thighs**: also for models without them.
- **Push-out helper at the front of the hip**: only when your model gets its
  own arm or ankle bones (**Your model's own arms**, or **Feet on the floor →
  Shorten the shins**).

After the next conversion, **Prepared output** says in one line which fixes
were applied, how many hip helper joints were found, and which could not reach
your model, and why.

## After changing it

Click **Prepare model** again. With **Legs** open, **Last conversion** in the
bar at the bottom then says how far the knees are from the hero's and how much
they stretch in a 90° bend.

> **If it goes wrong**
>
> - See [Knees stretch or the feet sit in the floor](../TROUBLESHOOTING.md#knees-stretch-or-the-feet-sit-in-the-floor).
> - The long explanation is in the guide's
>   [Leg joints](../MODEL_PREPARATION.md#leg-joints) section.
