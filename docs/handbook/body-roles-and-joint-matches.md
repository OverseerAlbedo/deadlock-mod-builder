# Prepare model: Body roles and Joint matches

These two tabs say where each bone of your model goes on the hero's skeleton.
The app fills them in by itself. Most of the time you never open them.

They are the boxes under **Found automatically**. In Simple mode they show only
when something needs your choice, or after you click **Edit matches**. In Expert
mode they are always there.

## Body roles

A body role is one of 17 joints every humanoid has: **Pelvis / hips**,
**Lower spine**, **Chest**, **Neck**, **Head**, and for each side the upper
arm, forearm, hand, thigh, shin and foot.

The table goes by body region and has three columns:

- **Joint**: the body joint.
- **Bone in your model**: the bone of your model that is this joint.
- **Bone on the hero**: the hero's bone it goes to.

To change one:

1. Click the joint's name. It lights up in the **Joint check** view.
2. Pick another bone in **Bone in your model**.
3. The joint's match changes with it.

The boxes above the table show only **Torso & head**, **Arms & hands** or
**Legs & feet**. A red line says when one bone has two roles.

![The Body roles tab beside the Joint check view with one joint selected](../images/handbook-body-roles.png)
*Body roles: the selected joint is marked in the Joint check view and lit in the table.*

For a model without a skeleton the tab shows a point (X, Y and Z) for each
joint instead of a bone.

## Joint matches

Your model has more bones than the 17 body joints: fingers, twist bones,
helpers. **Joint matches** says where each of them goes. Every bone that moves
part of the mesh needs a target before the model can be converted.

The quick ways, under **Quick fixes**:

- **Follow pelvis, keep offset**: every remaining pelvis suggestion in one
  click.
- **Follow suggested joints, keep offsets**: each bone follows the joint the
  app suggests.

One bone at a time:

1. Pick **Needs a match** above the list to see only the open ones, or type in
   the field **Name or label**.
2. Click a bone's name to see it in 3D.
3. Choose its target in the list, or click **Use proposed …**.

Many bones in one go: tick the bones (or click **Select filtered bones**), pick
a joint in **Choose a shared target…** in the row **Several at once**, then
click **Assign … to … selected bones**.

A bone that "follows" a joint moves with that joint and keeps its place. Its
own separate movement (a cloth helper swinging, for example) is not kept.

Some heroes have bones for one finger only besides the thumb. On such a hand,
the app makes your model's other fingers follow its finger on that chain, so
all fingers close round the gun together. A project saved before gets this
with **Refresh suggestions using my roles**.

Some rigs carry the skin of the arms on a second set of arm bones that start at
the shoulder and elbow joints beside the usual ones. The app matches these
bones to the hero's upper arm and forearm, like the arm bones they sit beside,
so the arms move with the hero's. In a project saved before, they may still
follow the shoulder: **Check for problems** then says so, and **Refresh the
matches** next to it puts them on the arms.

## After changing body roles

When you change a body role, the page says "Body roles changed." Click
**Refresh suggestions using my roles** so the matches use your choice. Prepare
model also refreshes them by itself before it converts.

## Mapping presets (Expert)

After a check that passes, **Save mapping preset** in the bar at the bottom
saves your matches. The next time the same rig is prepared for the same hero, the app
offers them by itself. A preset saved in version 0.14.6 with **Move the whole
character up or down** and the legs on the hero's joints, a pair that can no
longer be chosen, loads its matches; the project keeps its own **Feet on the
floor** choice, and **Notes** says that the preset's pair can no longer be
chosen.

> **If it goes wrong**
>
> - Joints are matched to the wrong bones on an unusual rig: see
>   [Models and mapping](../TROUBLESHOOTING.md#models-and-mapping).
> - Words such as body role, joint match and follow are in the
>   [glossary](glossary.md).
